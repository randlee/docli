//! Deterministic schema comparison using the closed [`rules::RULES`] table.
use super::report::{Change, ChangeOp, DiffReport, RuleRow};
use crate::schema_snapshot::{
    DatabaseSchema, EngineSnapshot, SchemaSet, TblsConstraint, TblsIndex, TblsTable,
};
use rules as r;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
pub mod rules;

pub fn diff_schema(old: &SchemaSet, new: &SchemaSet, old_name: &str, new_name: &str) -> DiffReport {
    let mut changes = Vec::new();
    let old_dbs = keyed(&old.databases, |x| x.name.as_str());
    let new_dbs = keyed(&new.databases, |x| x.name.as_str());
    for name in union_keys(&old_dbs, &new_dbs) {
        match (old_dbs.get(name), new_dbs.get(name)) {
            (None, Some(_)) => push(
                &mut changes,
                vec!["databases".into(), name.into()],
                ChangeOp::Added,
                None,
                None,
                None,
                &r::DATABASE_ADDED,
            ),
            (Some(_), None) => push(
                &mut changes,
                vec!["databases".into(), name.into()],
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::DATABASE_REMOVED,
            ),
            (Some(a), Some(b)) => diff_database(a, b, name, &mut changes),
            _ => unreachable!(),
        }
    }
    changes.sort_by(|a, b| {
        a.path()
            .cmp(b.path())
            .then_with(|| a.attribute().cmp(&b.attribute()))
            .then_with(|| op_order(a.op()).cmp(&op_order(b.op())))
            .then_with(|| a.rule_id().cmp(b.rule_id()))
    });
    DiffReport::new(old_name.to_owned(), new_name.to_owned(), changes)
}
fn diff_database(a: &DatabaseSchema, b: &DatabaseSchema, db: &str, out: &mut Vec<Change>) {
    let old = keyed(&a.engines, |x| x.engine.as_str());
    let new = keyed(&b.engines, |x| x.engine.as_str());
    for name in union_keys(&old, &new) {
        let path = vec!["databases".into(), db.into(), "engines".into(), name.into()];
        match (old.get(name), new.get(name)) {
            (None, Some(_)) => push(
                out,
                path,
                ChangeOp::Added,
                None,
                None,
                None,
                &r::ENGINE_ADDED,
            ),
            (Some(_), None) => push(
                out,
                path,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::ENGINE_REMOVED,
            ),
            (Some(x), Some(y)) => diff_engine(x, y, db, name, out),
            _ => unreachable!(),
        }
    }
}
fn diff_engine(
    a: &EngineSnapshot,
    b: &EngineSnapshot,
    db: &str,
    engine: &str,
    out: &mut Vec<Change>,
) {
    let old = keyed(&a.tbls.tables, |x| x.name.as_str());
    let new = keyed(&b.tbls.tables, |x| x.name.as_str());
    for name in union_keys(&old, &new) {
        let path = vec![
            "databases".into(),
            db.into(),
            "engines".into(),
            engine.into(),
            "tables".into(),
            name.into(),
        ];
        match (old.get(name), new.get(name)) {
            (None, Some(_)) => push(
                out,
                path,
                ChangeOp::Added,
                None,
                None,
                None,
                &r::TABLE_ADDED,
            ),
            (Some(_), None) => push(
                out,
                path,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::TABLE_REMOVED,
            ),
            (Some(x), Some(y)) => diff_table(x, y, path, out),
            _ => unreachable!(),
        }
    }
}
fn diff_table(a: &TblsTable, b: &TblsTable, path: Vec<String>, out: &mut Vec<Change>) {
    if a.kind != b.kind {
        scalar(
            out,
            &path,
            Some("type"),
            a.kind.as_ref(),
            b.kind.as_ref(),
            &r::TABLE_TYPE_CHANGED,
        );
    }
    if a.comment != b.comment {
        scalar(
            out,
            &path,
            Some("comment"),
            a.comment.as_ref(),
            b.comment.as_ref(),
            &r::TABLE_COMMENT_CHANGED,
        );
    }
    diff_columns(a, b, &path, out);
    diff_constraints_and_unique(a, b, &path, out);
    diff_indexes(a, b, &path, out);
    diff_triggers(a, b, &path, out);
}
fn diff_columns(a: &TblsTable, b: &TblsTable, path: &[String], out: &mut Vec<Change>) {
    let old = keyed(&a.columns, |x| x.name.as_str());
    let new = keyed(&b.columns, |x| x.name.as_str());
    for name in union_keys(&old, &new) {
        let mut p = path.to_vec();
        p.extend(["columns".into(), name.into()]);
        match (old.get(name), new.get(name)) {
            (None, Some(c)) => {
                let rule = if c.nullable == Some(true) {
                    &r::COLUMN_ADDED_NULLABLE
                } else if c.default.as_ref().is_some_and(|v| !v.is_null()) {
                    &r::COLUMN_ADDED_DEFAULTED
                } else {
                    &r::COLUMN_ADDED_REQUIRED
                };
                push(out, p, ChangeOp::Added, None, None, None, rule)
            }
            (Some(_), None) => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::COLUMN_REMOVED,
            ),
            (Some(x), Some(y)) => {
                if x.kind != y.kind {
                    scalar(
                        out,
                        &p,
                        Some("type"),
                        Some(&x.kind),
                        Some(&y.kind),
                        &r::COLUMN_TYPE_CHANGED,
                    )
                }
                if x.nullable != y.nullable {
                    let rule = match (x.nullable, y.nullable) {
                        (Some(false), Some(true)) => &r::COLUMN_NULLABLE_RELAXED,
                        (Some(true), Some(false)) => &r::COLUMN_NULLABLE_TIGHTENED,
                        _ => &r::OTHER,
                    };
                    scalar(
                        out,
                        &p,
                        Some("nullable"),
                        x.nullable.as_ref(),
                        y.nullable.as_ref(),
                        rule,
                    )
                }
                if x.default != y.default {
                    scalar(
                        out,
                        &p,
                        Some("default"),
                        x.default.as_ref(),
                        y.default.as_ref(),
                        &r::COLUMN_DEFAULT_CHANGED,
                    )
                }
                if x.comment != y.comment {
                    scalar(
                        out,
                        &p,
                        Some("comment"),
                        x.comment.as_ref(),
                        y.comment.as_ref(),
                        &r::COLUMN_COMMENT_CHANGED,
                    )
                }
            }
            _ => unreachable!(),
        }
    }
}
fn diff_constraints_and_unique(
    a: &TblsTable,
    b: &TblsTable,
    path: &[String],
    out: &mut Vec<Change>,
) {
    let old_constraints = keyed(&a.constraints, |x| x.name.as_str());
    let new_constraints = keyed(&b.constraints, |x| x.name.as_str());
    let old_backing = backing_indexes(a);
    let new_backing = backing_indexes(b);
    // Unique constraints and their backing indexes are one logical unique key.
    let old_unique = unique_constraints(&a.constraints);
    let new_unique = unique_constraints(&b.constraints);
    for name in union_keys(&old_unique, &new_unique) {
        let mut p = path.to_vec();
        p.extend(["unique".into(), name.into()]);
        match (old_unique.get(name), new_unique.get(name)) {
            (None, Some(_)) => push(out, p, ChangeOp::Added, None, None, None, &r::UNIQUE_ADDED),
            (Some(_), None) => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::UNIQUE_REMOVED,
            ),
            (Some(x), Some(y)) => {
                if x.kind != y.kind {
                    scalar(
                        out,
                        &p,
                        Some("type"),
                        Some(&x.kind),
                        Some(&y.kind),
                        &r::CONSTRAINT_MODIFIED,
                    )
                }
                if x.def != y.def {
                    scalar(
                        out,
                        &p,
                        Some("def"),
                        x.def.as_ref(),
                        y.def.as_ref(),
                        &r::CONSTRAINT_MODIFIED,
                    )
                }
            }
            _ => unreachable!(),
        }
    }
    for name in union_keys(&old_constraints, &new_constraints) {
        let x = old_constraints.get(name).copied();
        let y = new_constraints.get(name).copied();
        let is_unique = x.is_some_and(is_unique_constraint) || y.is_some_and(is_unique_constraint);
        if is_unique {
            continue;
        }
        let mut p = path.to_vec();
        p.extend(["constraints".into(), name.into()]);
        match (x, y) {
            (None, Some(c)) if is_supported_constraint(c) => push(
                out,
                p,
                ChangeOp::Added,
                None,
                None,
                None,
                &r::CONSTRAINT_ADDED,
            ),
            (Some(c), None) if is_supported_constraint(c) => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::CONSTRAINT_REMOVED,
            ),
            (Some(x), Some(y)) if is_supported_constraint(x) || is_supported_constraint(y) => {
                if x.kind != y.kind {
                    scalar(
                        out,
                        &p,
                        Some("type"),
                        Some(&x.kind),
                        Some(&y.kind),
                        &r::CONSTRAINT_MODIFIED,
                    )
                }
                if x.def != y.def {
                    scalar(
                        out,
                        &p,
                        Some("def"),
                        x.def.as_ref(),
                        y.def.as_ref(),
                        &r::CONSTRAINT_MODIFIED,
                    )
                }
            }
            _ => {}
        }
    }
    // Keep these sets live here: they are the precedence rule used by index diffing.
    let _ = (old_backing, new_backing);
}
fn diff_indexes(a: &TblsTable, b: &TblsTable, path: &[String], out: &mut Vec<Change>) {
    let old_backing = backing_indexes(a);
    let new_backing = backing_indexes(b);
    let old = keyed(&a.indexes, |x| x.name.as_str());
    let new = keyed(&b.indexes, |x| x.name.as_str());
    for name in union_keys(&old, &new) {
        let x = old.get(name).copied();
        let y = new.get(name).copied();
        if x.is_some_and(|i| old_backing.contains(i.name.as_str()))
            || y.is_some_and(|i| new_backing.contains(i.name.as_str()))
        {
            continue;
        }
        let old_unique = x.is_some_and(is_unique_index);
        let new_unique = y.is_some_and(is_unique_index);
        let mut p = path.to_vec();
        p.extend(["indexes".into(), name.into()]);
        match (x, y) {
            (None, Some(_)) if new_unique => {
                push(out, p, ChangeOp::Added, None, None, None, &r::UNIQUE_ADDED)
            }
            (Some(_), None) if old_unique => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::UNIQUE_REMOVED,
            ),
            (None, Some(_)) => push(out, p, ChangeOp::Added, None, None, None, &r::INDEX_ADDED),
            (Some(_), None) => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::INDEX_REMOVED,
            ),
            (Some(x), Some(y)) if x.def != y.def => {
                let rule = if old_unique || new_unique {
                    &r::OTHER
                } else {
                    &r::INDEX_MODIFIED
                };
                scalar(out, &p, Some("def"), x.def.as_ref(), y.def.as_ref(), rule)
            }
            _ => {}
        }
    }
}
fn diff_triggers(a: &TblsTable, b: &TblsTable, path: &[String], out: &mut Vec<Change>) {
    let old = keyed(&a.triggers, |x| x.name.as_str());
    let new = keyed(&b.triggers, |x| x.name.as_str());
    for name in union_keys(&old, &new) {
        let mut p = path.to_vec();
        p.extend(["triggers".into(), name.into()]);
        match (old.get(name), new.get(name)) {
            (None, Some(_)) => push(out, p, ChangeOp::Added, None, None, None, &r::TRIGGER_ADDED),
            (Some(_), None) => push(
                out,
                p,
                ChangeOp::Removed,
                None,
                None,
                None,
                &r::TRIGGER_REMOVED,
            ),
            (Some(x), Some(y)) if x.def != y.def => scalar(
                out,
                &p,
                Some("def"),
                x.def.as_ref(),
                y.def.as_ref(),
                &r::TRIGGER_MODIFIED,
            ),
            _ => {}
        }
    }
}

fn is_unique_constraint(c: &TblsConstraint) -> bool {
    matches!(
        c.kind.to_ascii_uppercase().as_str(),
        "PRIMARY KEY" | "UNIQUE"
    )
}
fn is_supported_constraint(c: &TblsConstraint) -> bool {
    matches!(
        c.kind.to_ascii_uppercase().as_str(),
        "FOREIGN KEY" | "FOREIGN_KEY" | "CHECK"
    )
}
fn is_unique_index(i: &TblsIndex) -> bool {
    i.def
        .as_deref()
        .is_some_and(|d| d.to_ascii_uppercase().contains("UNIQUE"))
}
fn backing_indexes(table: &TblsTable) -> BTreeSet<String> {
    table
        .indexes
        .iter()
        .filter(|i| {
            table
                .constraints
                .iter()
                .any(|c| is_unique_constraint(c) && (i.name == c.name || i.columns == c.columns))
        })
        .map(|i| i.name.clone())
        .collect()
}
fn unique_constraints(c: &[TblsConstraint]) -> BTreeMap<&str, &TblsConstraint> {
    c.iter()
        .filter(|x| is_unique_constraint(x))
        .map(|x| (x.name.as_str(), x))
        .collect()
}
fn keyed<'a, T>(items: &'a [T], key: impl Fn(&T) -> &str) -> BTreeMap<&'a str, &'a T> {
    items.iter().map(|v| (key(v), v)).collect()
}
fn union_keys<'a, T, U>(a: &BTreeMap<&'a str, &T>, b: &BTreeMap<&'a str, &U>) -> Vec<&'a str> {
    a.keys()
        .chain(b.keys())
        .copied()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
fn push(
    out: &mut Vec<Change>,
    path: Vec<String>,
    op: ChangeOp,
    attribute: Option<&str>,
    before: Option<Value>,
    after: Option<Value>,
    rule: &'static RuleRow,
) {
    out.push(Change::build(
        path,
        op,
        attribute.map(str::to_owned),
        before,
        after,
        rule,
    ));
}
fn scalar<T: Serialize + ?Sized>(
    out: &mut Vec<Change>,
    path: &[String],
    attribute: Option<&str>,
    before: Option<&T>,
    after: Option<&T>,
    rule: &'static RuleRow,
) {
    let before = before
        .map(serde_json::to_value)
        .transpose()
        .expect("serializable diff field");
    let after = after
        .map(serde_json::to_value)
        .transpose()
        .expect("serializable diff field");
    push(
        out,
        path.to_vec(),
        ChangeOp::Modified,
        attribute,
        before,
        after,
        rule,
    );
}
fn op_order(op: ChangeOp) -> u8 {
    match op {
        ChangeOp::Added => 0,
        ChangeOp::Removed => 1,
        ChangeOp::Modified => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rule_ids_are_unique() {
        let ids = rules::RULES.iter().map(|r| r.id).collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), rules::RULES.len());
    }
}
