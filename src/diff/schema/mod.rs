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
                .any(|c| i.name == c.name || i.columns == c.columns)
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
    use crate::schema_snapshot::{parse_snapshot, DatabaseSchema, SafeName};
    use serde_json::{json, Value};

    fn set(tables: Vec<Value>) -> SchemaSet {
        let db = SafeName::parse("demo", &[]).unwrap();
        let engine = SafeName::parse("sqlite", &[]).unwrap();
        let snapshot =
            parse_snapshot(&json!({"tables": tables}).to_string(), &db, &engine).unwrap();
        SchemaSet {
            databases: vec![DatabaseSchema {
                name: db,
                engines: vec![snapshot],
                membership: None,
            }],
        }
    }

    fn empty_database() -> SchemaSet {
        SchemaSet { databases: vec![] }
    }

    fn empty_engine() -> SchemaSet {
        let db = SafeName::parse("demo", &[]).unwrap();
        SchemaSet {
            databases: vec![DatabaseSchema {
                name: db,
                engines: vec![],
                membership: None,
            }],
        }
    }

    fn table(
        columns: Vec<Value>,
        constraints: Vec<Value>,
        mut indexes: Vec<Value>,
        triggers: Vec<Value>,
        extra: Value,
    ) -> Value {
        for index in &mut indexes {
            index["table"] = json!("widgets");
            index["columns"] = index.get("columns").cloned().unwrap_or_else(|| json!([]));
        }
        let mut base = json!({"name":"widgets", "columns":columns, "constraints":constraints, "indexes":indexes, "triggers":triggers});
        if let (Some(dst), Some(src)) = (base.as_object_mut(), extra.as_object()) {
            dst.extend(src.clone());
        }
        base
    }

    fn col(
        name: &str,
        kind: &str,
        nullable: Option<bool>,
        default: Option<Value>,
        comment: Option<&str>,
    ) -> Value {
        let mut value = json!({"name":name, "type":kind});
        if let Some(v) = nullable {
            value["nullable"] = json!(v);
        }
        if let Some(v) = default {
            value["default"] = v;
        }
        if let Some(v) = comment {
            value["comment"] = json!(v);
        }
        value
    }

    fn constraint(name: &str, kind: &str, def: Option<&str>, columns: &[&str]) -> Value {
        let mut value = json!({"name":name, "type":kind, "table":"widgets", "columns":columns});
        if let Some(v) = def {
            value["def"] = json!(v);
        }
        value
    }

    #[test]
    fn rule_ids_are_unique_and_every_rule_has_a_positive_fixture() {
        let empty = set(vec![]);
        let base_table = table(vec![], vec![], vec![], vec![], json!({}));
        let base = set(vec![base_table.clone()]);
        let cases = vec![
            (empty_database(), base.clone(), "SCHEMA.DATABASE.ADDED"),
            (base.clone(), empty_database(), "SCHEMA.DATABASE.REMOVED"),
            (empty_engine(), base.clone(), "SCHEMA.ENGINE.ADDED"),
            (base.clone(), empty_engine(), "SCHEMA.ENGINE.REMOVED"),
            (empty.clone(), base.clone(), "SCHEMA.TABLE.ADDED"),
            (base.clone(), empty, "SCHEMA.TABLE.REMOVED"),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![],
                    json!({"type":"table"}),
                )]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![],
                    json!({"type":"view"}),
                )]),
                "SCHEMA.TABLE.TYPE_CHANGED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.ADDED_NULLABLE",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![col("x", "int", Some(false), Some(json!(0)), None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.ADDED_DEFAULTED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![col("x", "int", Some(false), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.ADDED_REQUIRED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                "SCHEMA.COLUMN.REMOVED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(false), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.NULLABLE_RELAXED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "int", Some(false), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.NULLABLE_TIGHTENED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "text", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.TYPE_CHANGED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), Some(json!(0)), None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "int", Some(true), Some(json!(1)), None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.DEFAULT_CHANGED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), None, Some("a"))],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "int", Some(true), None, Some("b"))],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.COLUMN.COMMENT_CHANGED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![],
                    json!({"comment":"a"}),
                )]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![],
                    json!({"comment":"b"}),
                )]),
                "SCHEMA.TABLE.COMMENT_CHANGED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![json!({"name":"ix","def":"CREATE INDEX ix"})],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.INDEX.ADDED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![json!({"name":"ix","def":"CREATE INDEX ix"})],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                "SCHEMA.INDEX.REMOVED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![json!({"name":"ix","def":"CREATE INDEX ix"})],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![json!({"name":"ix","def":"CREATE INDEX ix(a)"})],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.INDEX.MODIFIED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![],
                    vec![constraint("uq", "UNIQUE", Some("UNIQUE(x)"), &["x"])],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.UNIQUE.ADDED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![constraint("uq", "UNIQUE", Some("UNIQUE(x)"), &["x"])],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                "SCHEMA.UNIQUE.REMOVED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![],
                    vec![constraint(
                        "fk",
                        "FOREIGN KEY",
                        Some("FOREIGN KEY(x)"),
                        &["x"],
                    )],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.CONSTRAINT.ADDED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![constraint("fk", "CHECK", Some("CHECK(x > 0)"), &["x"])],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                "SCHEMA.CONSTRAINT.REMOVED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![constraint("fk", "CHECK", Some("CHECK(x > 0)"), &["x"])],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![],
                    vec![constraint("fk", "CHECK", Some("CHECK(x > 1)"), &["x"])],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.CONSTRAINT.MODIFIED",
            ),
            (
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![json!({"name":"tr","def":"CREATE TRIGGER tr"})],
                    json!({}),
                )]),
                "SCHEMA.TRIGGER.ADDED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![json!({"name":"tr","def":"CREATE TRIGGER tr"})],
                    json!({}),
                )]),
                set(vec![table(vec![], vec![], vec![], vec![], json!({}))]),
                "SCHEMA.TRIGGER.REMOVED",
            ),
            (
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![json!({"name":"tr","def":"CREATE TRIGGER tr"})],
                    json!({}),
                )]),
                set(vec![table(
                    vec![],
                    vec![],
                    vec![],
                    vec![json!({"name":"tr","def":"CREATE TRIGGER tr2"})],
                    json!({}),
                )]),
                "SCHEMA.TRIGGER.MODIFIED",
            ),
            (
                set(vec![table(
                    vec![col("x", "int", Some(true), None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                set(vec![table(
                    vec![col("x", "int", None, None, None)],
                    vec![],
                    vec![],
                    vec![],
                    json!({}),
                )]),
                "SCHEMA.OTHER",
            ),
        ];
        assert_eq!(rules::RULES.len(), cases.len());
        let ids = rules::RULES.iter().map(|r| r.id).collect::<BTreeSet<_>>();
        assert_eq!(ids.len(), rules::RULES.len());
        let mut reached = BTreeSet::new();
        for (old, new, expected) in cases {
            let report = diff_schema(&old, &new, "old", "new");
            assert_eq!(report.changes.len(), 1, "{expected}");
            assert_eq!(report.changes[0].rule_id(), expected);
            reached.insert(expected);
        }
        assert_eq!(reached, ids);
    }

    #[test]
    fn ignored_fields_and_relation_changes_are_not_reported() {
        let before = json!({"desc":"old", "driver":{"x":1}, "tables":[{"name":"widgets","type":"table","def":"a","comment":"same","columns":[{"name":"x","type":"int","nullable":true,"extra1":1}],"triggers":[{"name":"tr","def":"same","comment":"old"}],"extra1":1}],"relations":[{"table":"widgets","def":"old"}],"extra1":1});
        let after = json!({"desc":"new", "driver":{"x":2}, "tables":[{"name":"widgets","type":"table","def":"b","comment":"same","columns":[{"name":"x","type":"int","nullable":true,"extra1":2}],"triggers":[{"name":"tr","def":"same","comment":"new"}],"extra2":1}],"relations":[{"table":"different","def":"new"}],"extra2":1});
        let db = SafeName::parse("demo", &[]).unwrap();
        let engine = SafeName::parse("sqlite", &[]).unwrap();
        let old = parse_snapshot(&before.to_string(), &db, &engine).unwrap();
        let new = parse_snapshot(&after.to_string(), &db, &engine).unwrap();
        let make = |snapshot| SchemaSet {
            databases: vec![DatabaseSchema {
                name: db.clone(),
                engines: vec![snapshot],
                membership: None,
            }],
        };
        assert!(diff_schema(&make(old), &make(new), "old", "new")
            .changes
            .is_empty());
    }

    #[test]
    fn self_diff_is_empty_and_changes_have_stable_path_attribute_order() {
        let snapshot = set(vec![table(
            vec![
                col("z", "int", Some(true), None, Some("old")),
                col("a", "int", Some(true), None, None),
            ],
            vec![],
            vec![],
            vec![],
            json!({"comment":"old"}),
        )]);
        assert!(diff_schema(&snapshot, &snapshot, "same", "same")
            .changes
            .is_empty());
        let changed = set(vec![table(
            vec![
                col("z", "text", Some(false), Some(json!(3)), Some("new")),
                col("a", "text", Some(false), None, None),
            ],
            vec![],
            vec![],
            vec![],
            json!({"comment":"new"}),
        )]);
        let report = diff_schema(&snapshot, &changed, "old", "new");
        let actual = report
            .changes
            .iter()
            .map(|change| {
                (
                    change.path().to_vec(),
                    change.attribute().unwrap_or("").to_owned(),
                )
            })
            .collect::<Vec<_>>();
        let mut expected = actual.clone();
        expected.sort();
        assert_eq!(actual, expected);
    }

    #[test]
    fn fk_and_unique_backing_indexes_emit_one_logical_change() {
        let before = set(vec![table(vec![], vec![], vec![], vec![], json!({}))]);
        let after = set(vec![table(
            vec![],
            vec![
                constraint("fk", "FOREIGN KEY", Some("FOREIGN KEY(x)"), &["x"]),
                constraint("widgets_pk", "PRIMARY KEY", None, &["id"]),
            ],
            vec![
                json!({"name":"fk","columns":["x"],"def":"CREATE INDEX fk"}),
                json!({"name":"widgets_pk","columns":["id"],"def":"CREATE INDEX widgets_pk"}),
            ],
            vec![],
            json!({}),
        )]);
        let report = diff_schema(&before, &after, "old", "new");
        assert_eq!(
            report
                .changes
                .iter()
                .map(Change::rule_id)
                .collect::<Vec<_>>(),
            ["SCHEMA.CONSTRAINT.ADDED", "SCHEMA.UNIQUE.ADDED"]
        );
    }

    #[test]
    fn readme_rule_table_matches_the_single_rule_table() {
        let readme = include_str!("../../../README.md");
        let documented = readme
            .lines()
            .filter(|line| line.starts_with("| `SCHEMA."))
            .map(|line| {
                let cells = line.split('|').map(str::trim).collect::<Vec<_>>();
                (cells[1].trim_matches('`').to_owned(), cells[2].to_owned())
            })
            .collect::<Vec<_>>();
        let actual = rules::RULES
            .iter()
            .map(|rule| {
                (
                    rule.id.to_owned(),
                    format!("`{:?}`", rule.compatibility).to_ascii_lowercase(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(documented, actual);
    }
}
