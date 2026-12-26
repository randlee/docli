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

/// Compare validated schema sets, rejecting duplicate names and invalid relations.
pub fn diff_schema(
    old: &SchemaSet,
    new: &SchemaSet,
    old_name: &str,
    new_name: &str,
) -> Result<DiffReport, crate::input_error::InputError> {
    crate::schema_snapshot::check_set(old)?;
    crate::schema_snapshot::check_set(new)?;
    Ok(diff_schema_unchecked(old, new, old_name, new_name))
}
fn diff_schema_unchecked(
    old: &SchemaSet,
    new: &SchemaSet,
    old_name: &str,
    new_name: &str,
) -> DiffReport {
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
    sort_changes(&mut changes);
    DiffReport::new(old_name.to_owned(), new_name.to_owned(), changes)
}
fn sort_changes(changes: &mut [Change]) {
    changes.sort_by(|a, b| {
        a.path()
            .cmp(b.path())
            .then_with(|| a.attribute().cmp(&b.attribute()))
            .then_with(|| op_order(a.op()).cmp(&op_order(b.op())))
            .then_with(|| a.rule_id().cmp(b.rule_id()))
    });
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
    diff_named_constraints(a, b, path, out);
    diff_unnamed_constraints(a, b, path, out);
}

fn diff_named_constraints(a: &TblsTable, b: &TblsTable, path: &[String], out: &mut Vec<Change>) {
    let old_named = named_constraints(&a.constraints);
    let new_named = named_constraints(&b.constraints);
    for name in union_keys(&old_named, &new_named) {
        let x = old_named.get(name).copied();
        let y = new_named.get(name).copied();
        let mut p = path.to_vec();
        let unique_path = x.is_some_and(is_unique_constraint)
            && y.is_some_and(is_unique_constraint)
            || x.is_none() && y.is_some_and(is_unique_constraint)
            || y.is_none() && x.is_some_and(is_unique_constraint);
        p.extend([
            if unique_path { "unique" } else { "constraints" }.into(),
            name.into(),
        ]);
        match (x, y) {
            (None, Some(c)) => push_constraint(out, p, c, ChangeOp::Added),
            (Some(c), None) => push_constraint(out, p, c, ChangeOp::Removed),
            (Some(x), Some(y)) => {
                if normalized_constraint_kind(&x.kind) != normalized_constraint_kind(&y.kind) {
                    scalar(
                        out,
                        &p,
                        Some("type"),
                        Some(&x.kind),
                        Some(&y.kind),
                        &r::OTHER,
                    );
                } else if x.def != y.def {
                    let rule = if is_classified_constraint(x) {
                        &r::CONSTRAINT_MODIFIED
                    } else {
                        &r::OTHER
                    };
                    scalar(out, &p, Some("def"), x.def.as_ref(), y.def.as_ref(), rule);
                }
            }
            _ => unreachable!(),
        }
    }
}

fn diff_unnamed_constraints(a: &TblsTable, b: &TblsTable, path: &[String], out: &mut Vec<Change>) {
    // tbls uses hyphen and some versions use an empty name for anonymous
    // constraints. Compare those as multisets so duplicate definitions and
    // count-only changes remain visible. Pair one old and one new surplus of
    // the same type as a modification; larger or cross-type surpluses remain
    // additions and removals because their pairing is ambiguous.
    let old_unnamed = unnamed_constraint_counts(&a.constraints);
    let new_unnamed = unnamed_constraint_counts(&b.constraints);
    let mut old_surplus = BTreeMap::<String, Vec<&TblsConstraint>>::new();
    let mut new_surplus = BTreeMap::<String, Vec<&TblsConstraint>>::new();
    for (key, (old_count, constraint)) in &old_unnamed {
        let new_count = new_unnamed.get(key).map_or(0, |(count, _)| *count);
        old_surplus
            .entry(key.0.clone())
            .or_default()
            .extend(std::iter::repeat_n(
                *constraint,
                old_count.saturating_sub(new_count),
            ));
    }
    for (key, (new_count, constraint)) in &new_unnamed {
        let old_count = old_unnamed.get(key).map_or(0, |(count, _)| *count);
        new_surplus
            .entry(key.0.clone())
            .or_default()
            .extend(std::iter::repeat_n(
                *constraint,
                new_count.saturating_sub(old_count),
            ));
    }
    let kinds = old_surplus
        .keys()
        .chain(new_surplus.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    for kind in kinds {
        let old = old_surplus.get(&kind).map_or(&[][..], Vec::as_slice);
        let new = new_surplus.get(&kind).map_or(&[][..], Vec::as_slice);
        diff_unnamed_constraint_surplus(old, new, path, out);
    }
}

fn diff_unnamed_constraint_surplus(
    old: &[&TblsConstraint],
    new: &[&TblsConstraint],
    path: &[String],
    out: &mut Vec<Change>,
) {
    if let ([before], [after]) = (old, new) {
        let collection = if is_unique_constraint(before) {
            "unique"
        } else {
            "constraints"
        };
        let mut p = path.to_vec();
        p.extend([collection.into(), "-".into()]);
        scalar(
            out,
            &p,
            Some("def"),
            before.def.as_ref(),
            after.def.as_ref(),
            &r::CONSTRAINT_MODIFIED,
        );
        return;
    }
    for constraint in old {
        let collection = if is_unique_constraint(constraint) {
            "unique"
        } else {
            "constraints"
        };
        let mut p = path.to_vec();
        p.extend([collection.into(), "-".into()]);
        push_constraint(out, p, constraint, ChangeOp::Removed);
    }
    for constraint in new {
        let collection = if is_unique_constraint(constraint) {
            "unique"
        } else {
            "constraints"
        };
        let mut p = path.to_vec();
        p.extend([collection.into(), "-".into()]);
        push_constraint(out, p, constraint, ChangeOp::Added);
    }
}
fn push_constraint(
    out: &mut Vec<Change>,
    path: Vec<String>,
    constraint: &TblsConstraint,
    op: ChangeOp,
) {
    let rule = match (
        is_unique_constraint(constraint),
        is_supported_constraint(constraint),
        op,
    ) {
        (true, _, ChangeOp::Added) => &r::UNIQUE_ADDED,
        (true, _, ChangeOp::Removed) => &r::UNIQUE_REMOVED,
        (_, true, ChangeOp::Added) => &r::CONSTRAINT_ADDED,
        (_, true, ChangeOp::Removed) => &r::CONSTRAINT_REMOVED,
        _ => &r::OTHER,
    };
    push(out, path, op, None, None, None, rule);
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
        normalized_constraint_kind(&c.kind).as_str(),
        "PRIMARY KEY" | "UNIQUE"
    )
}
fn is_supported_constraint(c: &TblsConstraint) -> bool {
    matches!(
        normalized_constraint_kind(&c.kind).as_str(),
        "FOREIGN KEY" | "CHECK"
    )
}
fn is_classified_constraint(c: &TblsConstraint) -> bool {
    is_unique_constraint(c) || is_supported_constraint(c)
}
fn normalized_constraint_kind(kind: &str) -> String {
    kind.trim().to_ascii_uppercase().replace('_', " ")
}
fn normalized_constraint_def(def: Option<&str>) -> Option<String> {
    def.map(|value| value.trim().to_owned())
}
fn is_unnamed_constraint(c: &TblsConstraint) -> bool {
    c.name.is_empty() || c.name == "-"
}
fn named_constraints(constraints: &[TblsConstraint]) -> BTreeMap<&str, &TblsConstraint> {
    constraints
        .iter()
        .filter(|c| !is_unnamed_constraint(c))
        .map(|c| (c.name.as_str(), c))
        .collect()
}
type UnnamedConstraintKey = (String, Option<String>);
fn unnamed_constraint_counts(
    constraints: &[TblsConstraint],
) -> BTreeMap<UnnamedConstraintKey, (usize, &TblsConstraint)> {
    let mut counts = BTreeMap::new();
    for constraint in constraints.iter().filter(|c| is_unnamed_constraint(c)) {
        let key = (
            normalized_constraint_kind(&constraint.kind),
            normalized_constraint_def(constraint.def.as_deref()),
        );
        counts
            .entry(key)
            .and_modify(|(count, _)| *count += 1)
            .or_insert((1, constraint));
    }
    counts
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
fn keyed<T>(items: &[T], key: impl Fn(&T) -> &str) -> BTreeMap<&str, &T> {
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
    use super::diff_schema_unchecked as diff_schema;
    use super::*;
    use crate::diff::report::Compatibility;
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
            assert_eq!(
                report.changes[0].compatibility(),
                expected_compatibility(expected),
                "{expected}"
            );
            reached.insert(expected);
        }
        assert_eq!(reached, ids);
    }

    fn expected_compatibility(id: &str) -> Compatibility {
        match id {
            "SCHEMA.DATABASE.ADDED"
            | "SCHEMA.ENGINE.ADDED"
            | "SCHEMA.TABLE.ADDED"
            | "SCHEMA.COLUMN.ADDED_NULLABLE"
            | "SCHEMA.COLUMN.ADDED_DEFAULTED"
            | "SCHEMA.COLUMN.NULLABLE_RELAXED"
            | "SCHEMA.COLUMN.COMMENT_CHANGED"
            | "SCHEMA.TABLE.COMMENT_CHANGED"
            | "SCHEMA.INDEX.ADDED"
            | "SCHEMA.INDEX.REMOVED"
            | "SCHEMA.INDEX.MODIFIED"
            | "SCHEMA.UNIQUE.REMOVED"
            | "SCHEMA.CONSTRAINT.REMOVED" => Compatibility::Compatible,
            "SCHEMA.DATABASE.REMOVED"
            | "SCHEMA.ENGINE.REMOVED"
            | "SCHEMA.TABLE.REMOVED"
            | "SCHEMA.COLUMN.ADDED_REQUIRED"
            | "SCHEMA.COLUMN.REMOVED"
            | "SCHEMA.COLUMN.NULLABLE_TIGHTENED"
            | "SCHEMA.UNIQUE.ADDED"
            | "SCHEMA.CONSTRAINT.ADDED" => Compatibility::Breaking,
            "SCHEMA.TABLE.TYPE_CHANGED"
            | "SCHEMA.COLUMN.TYPE_CHANGED"
            | "SCHEMA.COLUMN.DEFAULT_CHANGED"
            | "SCHEMA.CONSTRAINT.MODIFIED"
            | "SCHEMA.TRIGGER.ADDED"
            | "SCHEMA.TRIGGER.REMOVED"
            | "SCHEMA.TRIGGER.MODIFIED"
            | "SCHEMA.OTHER" => Compatibility::Unknown,
            _ => panic!("missing expected compatibility for {id}"),
        }
    }

    #[test]
    fn unnamed_constraints_are_compared_as_multisets() {
        let checks_named = |name: &str, defs: &[&str]| {
            set(vec![table(
                vec![],
                defs.iter()
                    .map(|def| constraint(name, "CHECK", Some(def), &["x"]))
                    .collect(),
                vec![],
                vec![],
                json!({}),
            )])
        };
        let named_check = |defs: &[&str]| checks_named("-", defs);
        let check_a = named_check(&["CHECK (a > 0)"]);
        let check_b = named_check(&["CHECK (b > 0)"]);
        let check_ab = named_check(&["CHECK (a > 0)", "CHECK (b > 0)"]);
        let check_cd = named_check(&["CHECK (c > 0)", "CHECK (d > 0)"]);
        let check_abc = named_check(&["CHECK (a > 0)", "CHECK (b > 0)", "CHECK (c > 0)"]);
        let check_aa = named_check(&["CHECK (a > 0)", "CHECK (a > 0)"]);

        let cases = [
            (&check_b, &check_ab, ChangeOp::Added),
            (&check_ab, &check_b, ChangeOp::Removed),
            (&check_ab, &check_abc, ChangeOp::Added),
            (&check_a, &check_aa, ChangeOp::Added),
        ];
        for (old, new, op) in cases {
            let report = diff_schema(old, new, "old", "new");
            assert_eq!(report.changes.len(), 1);
            let expected_rule = match op {
                ChangeOp::Added => "SCHEMA.CONSTRAINT.ADDED",
                ChangeOp::Removed => "SCHEMA.CONSTRAINT.REMOVED",
                ChangeOp::Modified => unreachable!(),
            };
            assert_eq!(report.changes[0].rule_id(), expected_rule);
            assert_eq!(
                report.changes[0].compatibility(),
                expected_compatibility(expected_rule)
            );
            assert_eq!(report.changes[0].op(), op);
        }

        for (old, new, expected_added, expected_removed) in
            [(&check_a, &check_cd, 2, 1), (&check_cd, &check_a, 1, 2)]
        {
            let report = diff_schema(old, new, "old", "new");
            assert_eq!(report.changes.len(), 3);
            assert_eq!(
                report
                    .changes
                    .iter()
                    .filter(|change| change.rule_id() == "SCHEMA.CONSTRAINT.ADDED")
                    .count(),
                expected_added
            );
            assert_eq!(
                report
                    .changes
                    .iter()
                    .filter(|change| change.rule_id() == "SCHEMA.CONSTRAINT.REMOVED")
                    .count(),
                expected_removed
            );
        }

        let edited = diff_schema(&check_a, &check_b, "old", "new");
        assert_eq!(edited.changes.len(), 1);
        assert_eq!(edited.changes[0].rule_id(), "SCHEMA.CONSTRAINT.MODIFIED");
        assert_eq!(edited.changes[0].attribute(), Some("def"));
        assert_eq!(edited.changes[0].before(), Some(&json!("CHECK (a > 0)")));
        assert_eq!(edited.changes[0].after(), Some(&json!("CHECK (b > 0)")));
        assert_eq!(edited.changes[0].compatibility(), Compatibility::Unknown);
        assert_eq!(edited.summary.unknown, 1);
        assert!(edited.changes[0]
            .path()
            .ends_with(&["constraints".to_owned(), "-".to_owned()]));

        for name in ["-", ""] {
            let old = checks_named(name, &["CHECK (a > 0)"]);
            let new = checks_named(name, &["CHECK (b > 0)"]);
            let report = diff_schema(&old, &new, "old", "new");
            assert_eq!(report.changes.len(), 1);
            assert!(report.changes[0]
                .path()
                .ends_with(&["constraints".to_owned(), "-".to_owned()]));

            let old = checks_named(name, &["CHECK (a > 0)", "CHECK (b > 0)"]);
            let new = checks_named(name, &["CHECK (a > 0)"]);
            let report = diff_schema(&old, &new, "old", "new");
            let removed = report
                .changes
                .iter()
                .find(|change| change.rule_id() == "SCHEMA.CONSTRAINT.REMOVED")
                .expect("one unnamed check is removed");
            assert!(removed
                .path()
                .ends_with(&["constraints".to_owned(), "-".to_owned()]));
        }

        let unique_constraints = |name: &str, def: &str| {
            set(vec![table(
                vec![],
                vec![constraint(name, "UNIQUE", Some(def), &["x"])],
                vec![],
                vec![],
                json!({}),
            )])
        };
        let unique_edit = diff_schema(
            &unique_constraints("", "UNIQUE (a)"),
            &unique_constraints("", "UNIQUE (b)"),
            "old",
            "new",
        );
        assert_eq!(unique_edit.changes.len(), 1);
        assert_eq!(
            unique_edit.changes[0].rule_id(),
            "SCHEMA.CONSTRAINT.MODIFIED"
        );
        assert_eq!(
            unique_edit.changes[0].compatibility(),
            Compatibility::Unknown
        );
        assert!(unique_edit.changes[0]
            .path()
            .ends_with(&["unique".to_owned(), "-".to_owned()]));

        let ambiguous_two_to_two = diff_schema(&check_ab, &check_cd, "old", "new");
        assert_eq!(ambiguous_two_to_two.changes.len(), 4);
        assert_eq!(ambiguous_two_to_two.summary.breaking, 2);
        assert_eq!(ambiguous_two_to_two.summary.compatible, 2);
        assert!(ambiguous_two_to_two.changes.iter().all(|change| matches!(
            change.rule_id(),
            "SCHEMA.CONSTRAINT.ADDED" | "SCHEMA.CONSTRAINT.REMOVED"
        )));

        let foreign_key = set(vec![table(
            vec![],
            vec![constraint(
                "-",
                "FOREIGN KEY",
                Some("FOREIGN KEY (x)"),
                &["x"],
            )],
            vec![],
            vec![],
            json!({}),
        )]);
        let cross_type = diff_schema(&check_a, &foreign_key, "old", "new");
        assert_eq!(cross_type.changes.len(), 2);
        assert_eq!(
            cross_type
                .changes
                .iter()
                .map(Change::rule_id)
                .collect::<Vec<_>>(),
            ["SCHEMA.CONSTRAINT.ADDED", "SCHEMA.CONSTRAINT.REMOVED"]
        );
        assert_eq!(cross_type.summary.breaking, 1);
        assert_eq!(cross_type.summary.compatible, 1);

        let empty_after = named_check(&[]);
        let removed = diff_schema(&check_a, &empty_after, "old", "new");
        assert_eq!(removed.changes.len(), 1);
        assert_eq!(removed.changes[0].rule_id(), "SCHEMA.CONSTRAINT.REMOVED");
        assert_eq!(
            removed.changes[0].compatibility(),
            Compatibility::Compatible
        );

        let literal_spaces = named_check(&["CHECK (value = 'a  b')"]);
        let one_literal_space = named_check(&["CHECK (value = 'a b')"]);
        let meaningful_space_change =
            diff_schema(&literal_spaces, &one_literal_space, "old", "new");
        assert_eq!(meaningful_space_change.changes.len(), 1);
        assert_eq!(
            meaningful_space_change.changes[0].rule_id(),
            "SCHEMA.CONSTRAINT.MODIFIED"
        );

        let padded = named_check(&["  CHECK (a > 0)  "]);
        let trimmed = named_check(&["CHECK (a > 0)"]);
        assert!(diff_schema(&padded, &trimmed, "old", "new")
            .changes
            .is_empty());

        let empty_name_pair = checks_named("", &["CHECK (a > 0)", "CHECK (b > 0)"]);
        let empty_name_single = checks_named("", &["CHECK (a > 0)"]);
        let empty_name_removed = diff_schema(&empty_name_pair, &empty_name_single, "old", "new");
        assert_eq!(empty_name_removed.changes.len(), 1);
        assert_eq!(
            empty_name_removed.changes[0].rule_id(),
            "SCHEMA.CONSTRAINT.REMOVED"
        );
        assert_eq!(
            empty_name_removed.changes[0].compatibility(),
            Compatibility::Compatible
        );
    }

    #[test]
    fn unsupported_constraint_kinds_are_unknown_changes() {
        let no_constraints = set(vec![table(vec![], vec![], vec![], vec![], json!({}))]);
        let exclude = set(vec![table(
            vec![],
            vec![constraint(
                "ex",
                "EXCLUDE",
                Some("EXCLUDE USING gist"),
                &["x"],
            )],
            vec![],
            vec![],
            json!({}),
        )]);
        let added = diff_schema(&no_constraints, &exclude, "old", "new");
        assert_eq!(added.changes.len(), 1);
        assert_eq!(added.changes[0].rule_id(), "SCHEMA.OTHER");
        assert_eq!(added.changes[0].compatibility(), Compatibility::Unknown);

        let removed = diff_schema(&exclude, &no_constraints, "old", "new");
        assert_eq!(removed.changes.len(), 1);
        assert_eq!(removed.changes[0].rule_id(), "SCHEMA.OTHER");
        assert_eq!(removed.changes[0].compatibility(), Compatibility::Unknown);

        let foreign_key = set(vec![table(
            vec![],
            vec![constraint(
                "same",
                "FOREIGN KEY",
                Some("FOREIGN KEY (x)"),
                &["x"],
            )],
            vec![],
            vec![],
            json!({}),
        )]);
        let unique = set(vec![table(
            vec![],
            vec![constraint("same", "UNIQUE", Some("UNIQUE (x)"), &["x"])],
            vec![],
            vec![],
            json!({}),
        )]);
        let changed_kind = diff_schema(&foreign_key, &unique, "old", "new");
        assert_eq!(changed_kind.changes.len(), 1);
        assert_eq!(changed_kind.changes[0].rule_id(), "SCHEMA.OTHER");
        assert_eq!(
            changed_kind.changes[0].compatibility(),
            Compatibility::Unknown
        );
    }

    #[test]
    fn constraint_and_index_near_misses_keep_classification() {
        let no_constraints = set(vec![table(vec![], vec![], vec![], vec![], json!({}))]);
        let foreign_key_spelling = set(vec![table(
            vec![],
            vec![constraint(
                "fk",
                "FOREIGN_KEY",
                Some("FOREIGN KEY (x)"),
                &["x"],
            )],
            vec![],
            vec![],
            json!({}),
        )]);
        let fk = diff_schema(&no_constraints, &foreign_key_spelling, "old", "new");
        assert_eq!(fk.changes.len(), 1);
        assert_eq!(fk.changes[0].rule_id(), "SCHEMA.CONSTRAINT.ADDED");
        assert_eq!(fk.changes[0].compatibility(), Compatibility::Breaking);

        let unique_index = set(vec![table(
            vec![],
            vec![],
            vec![json!({"name":"u_x","def":"CREATE UNIQUE INDEX u_x","columns":["x"]})],
            vec![],
            json!({}),
        )]);
        let removed_index = diff_schema(&unique_index, &no_constraints, "old", "new");
        assert_eq!(removed_index.changes.len(), 1);
        assert_eq!(removed_index.changes[0].rule_id(), "SCHEMA.UNIQUE.REMOVED");
        assert_eq!(
            removed_index.changes[0].compatibility(),
            Compatibility::Compatible
        );

        let named_constraint = set(vec![table(
            vec![],
            vec![constraint(
                "same",
                "FOREIGN KEY",
                Some("FOREIGN KEY (x)"),
                &["x"],
            )],
            vec![],
            vec![],
            json!({}),
        )]);
        let same_name_index = set(vec![table(
            vec![],
            vec![constraint(
                "same",
                "FOREIGN KEY",
                Some("FOREIGN KEY (x)"),
                &["x"],
            )],
            vec![json!({"name":"same","def":"CREATE INDEX same","columns":["unrelated"]})],
            vec![],
            json!({}),
        )]);
        assert!(
            diff_schema(&named_constraint, &same_name_index, "old", "new")
                .changes
                .is_empty()
        );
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
    fn change_order_uses_path_attribute_operation_and_rule_id() {
        static RULE_A: RuleRow = RuleRow::new("A.RULE", Compatibility::Unknown, "a");
        static RULE_Z: RuleRow = RuleRow::new("Z.RULE", Compatibility::Unknown, "z");
        let change = |path: &[&str], attribute: &str, op, rule| {
            Change::build(
                path.iter().map(|part| (*part).to_owned()).collect(),
                op,
                Some(attribute.to_owned()),
                None,
                None,
                rule,
            )
        };
        let mut changes = vec![
            change(&["a"], "z", ChangeOp::Modified, &RULE_Z),
            change(&["a"], "a", ChangeOp::Modified, &RULE_Z),
            change(&["a"], "a", ChangeOp::Modified, &RULE_A),
            change(&["a"], "a", ChangeOp::Added, &RULE_A),
            change(&["b"], "a", ChangeOp::Added, &RULE_A),
        ];
        sort_changes(&mut changes);
        let actual = changes
            .iter()
            .map(|change| {
                (
                    change.path().to_vec(),
                    change.attribute().unwrap().to_owned(),
                    change.op(),
                    change.rule_id(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            actual,
            [
                (vec!["a".into()], "a".into(), ChangeOp::Added, "A.RULE"),
                (vec!["a".into()], "a".into(), ChangeOp::Modified, "A.RULE"),
                (vec!["a".into()], "a".into(), ChangeOp::Modified, "Z.RULE"),
                (vec!["a".into()], "z".into(), ChangeOp::Modified, "Z.RULE"),
                (vec!["b".into()], "a".into(), ChangeOp::Added, "A.RULE"),
            ]
        );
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
