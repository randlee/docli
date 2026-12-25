//! Typed tbls snapshot inputs. Filesystem access and JSON Schema validation live in `ops`.
use crate::input_error::InputError;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct SafeName(String);
impl SafeName {
    /// Validate a safe database, engine, or release identifier.
    pub fn new(value: &str) -> Result<Self, String> {
        Self::parse(value, crate::search::RESERVED_NAMES)
    }
    pub(crate) fn parse(s: &str, reserved: &[&str]) -> Result<Self, String> {
        let valid = (1..=64).contains(&s.len())
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            && s.as_bytes().first().is_some_and(u8::is_ascii_alphanumeric)
            && s.as_bytes().last().is_some_and(u8::is_ascii_alphanumeric)
            && !s.contains("..")
            && !reserved.iter().any(|r| r.eq_ignore_ascii_case(s));
        if valid {
            Ok(Self(s.to_owned()))
        } else {
            Err(format!("invalid or reserved name {s:?}"))
        }
    }
    #[cfg(all(test, feature = "render"))]
    pub(crate) fn unchecked_for_renderer_test(value: &str) -> Self {
        Self(value.to_owned())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl<'de> Deserialize<'de> for SafeName {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(&value, crate::search::RESERVED_NAMES).map_err(serde::de::Error::custom)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SchemaSet {
    pub databases: Vec<DatabaseSchema>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct DatabaseSchema {
    pub name: SafeName,
    pub engines: Vec<EngineSnapshot>,
    pub membership: Option<Membership>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct EngineSnapshot {
    pub engine: SafeName,
    pub source: String,
    pub tbls: TblsSchema,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsSchema {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub desc: Option<String>,
    #[serde(default)]
    pub tables: Vec<TblsTable>,
    #[serde(default)]
    pub relations: Vec<TblsRelation>,
    #[serde(default)]
    pub driver: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsTable {
    pub name: String,
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(default)]
    pub columns: Vec<TblsColumn>,
    #[serde(default)]
    pub indexes: Vec<TblsIndex>,
    #[serde(default)]
    pub constraints: Vec<TblsConstraint>,
    #[serde(default)]
    pub triggers: Vec<TblsTrigger>,
    #[serde(default)]
    pub def: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsColumn {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub nullable: Option<bool>,
    #[serde(default)]
    pub default: Option<Value>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsIndex {
    pub name: String,
    #[serde(default)]
    pub def: Option<String>,
    pub table: String,
    pub columns: Vec<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsConstraint {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub def: Option<String>,
    pub table: String,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub referenced_table: Option<String>,
    #[serde(default)]
    pub referenced_columns: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsTrigger {
    pub name: String,
    #[serde(default)]
    pub def: Option<String>,
    #[serde(default)]
    pub comment: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct TblsRelation {
    pub table: String,
    #[serde(default)]
    pub columns: Vec<String>,
    #[serde(default)]
    pub cardinality: Option<String>,
    #[serde(default)]
    pub parent_table: Option<String>,
    #[serde(default)]
    pub parent_columns: Vec<String>,
    #[serde(default)]
    pub parent_cardinality: Option<String>,
    pub def: String,
    #[serde(rename = "virtual", default)]
    pub virtual_: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Membership {
    pub shared: Vec<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl SchemaSet {
    pub fn new(databases: Vec<DatabaseSchema>) -> Self {
        Self { databases }
    }
}
impl DatabaseSchema {
    pub fn new(
        name: SafeName,
        engines: Vec<EngineSnapshot>,
        membership: Option<Membership>,
    ) -> Self {
        Self {
            name,
            engines,
            membership,
        }
    }
}
impl EngineSnapshot {
    pub fn new(engine: SafeName, source: String, tbls: TblsSchema) -> Self {
        Self {
            engine,
            source,
            tbls,
        }
    }
}
impl Default for TblsSchema {
    fn default() -> Self {
        Self::new()
    }
}
impl TblsSchema {
    pub fn new() -> Self {
        Self {
            name: None,
            desc: None,
            tables: vec![],
            relations: vec![],
            driver: None,
            extra: Map::new(),
        }
    }
}
impl Membership {
    pub fn new(shared: Vec<String>) -> Self {
        Self {
            shared,
            extra: Map::new(),
        }
    }
}
impl TblsTable {
    pub fn new(name: String) -> Self {
        Self {
            name,
            kind: None,
            comment: None,
            columns: vec![],
            indexes: vec![],
            constraints: vec![],
            triggers: vec![],
            def: None,
            extra: Map::new(),
        }
    }
}
impl TblsColumn {
    pub fn new(name: String, kind: String) -> Self {
        Self {
            name,
            kind,
            nullable: None,
            default: None,
            comment: None,
            extra: Map::new(),
        }
    }
}
impl TblsIndex {
    pub fn new(name: String, table: String, columns: Vec<String>) -> Self {
        Self {
            name,
            def: None,
            table,
            columns,
            comment: None,
            extra: Map::new(),
        }
    }
}
impl TblsConstraint {
    pub fn new(name: String, kind: String, table: String) -> Self {
        Self {
            name,
            kind,
            def: None,
            table,
            columns: vec![],
            referenced_table: None,
            referenced_columns: vec![],
            extra: Map::new(),
        }
    }
}
impl TblsTrigger {
    pub fn new(name: String) -> Self {
        Self {
            name,
            def: None,
            comment: None,
            extra: Map::new(),
        }
    }
}
impl TblsRelation {
    pub fn new(table: String, def: String) -> Self {
        Self {
            table,
            columns: vec![],
            cardinality: None,
            parent_table: None,
            parent_columns: vec![],
            parent_cardinality: None,
            def,
            virtual_: None,
            extra: Map::new(),
        }
    }
}

pub fn parse_snapshot(
    json: &str,
    database: &SafeName,
    engine: &SafeName,
) -> Result<EngineSnapshot, InputError> {
    let file = format!("{}/{}.tbls.json", database.as_str(), engine.as_str());
    let mut deserializer = serde_json::Deserializer::from_str(json);
    let tbls: TblsSchema =
        serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
            let key = serde_path_to_json_pointer(&error.path().to_string());
            InputError::new(&file, key, error.inner().to_string())
        })?;
    Ok(EngineSnapshot {
        engine: engine.clone(),
        source: file,
        tbls,
    })
}

fn serde_path_to_json_pointer(path: &str) -> String {
    if path.is_empty() || path == "." {
        return String::new();
    }
    let mut pointer = String::new();
    let mut segment = String::new();
    let mut chars = path.trim_start_matches('.').chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '.' => push_pointer_segment(&mut pointer, &mut segment),
            '[' => {
                push_pointer_segment(&mut pointer, &mut segment);
                let mut index = String::new();
                for index_char in chars.by_ref() {
                    if index_char == ']' {
                        break;
                    }
                    index.push(index_char);
                }
                push_pointer_segment(&mut pointer, &mut index);
            }
            _ => segment.push(ch),
        }
    }
    push_pointer_segment(&mut pointer, &mut segment);
    pointer
}

fn push_pointer_segment(pointer: &mut String, segment: &mut String) {
    if segment.is_empty() {
        return;
    }
    pointer.push('/');
    pointer.push_str(&segment.replace('~', "~0").replace('/', "~1"));
    segment.clear();
}

pub fn check_set(set: &SchemaSet) -> Result<(), InputError> {
    let mut dbs = BTreeSet::new();
    for db in &set.databases {
        if crate::search::SCHEMA_RESERVED_NAMES
            .iter()
            .any(|name| name.eq_ignore_ascii_case(db.name.as_str()))
        {
            return Err(InputError::new(
                db.name.as_str(),
                "",
                "reserved database name",
            ));
        }
        if !dbs.insert(db.name.as_str().to_ascii_lowercase()) {
            return Err(InputError::new(
                db.name.as_str(),
                "",
                "duplicate database name",
            ));
        }
        let mut engines = BTreeSet::new();
        for snapshot in &db.engines {
            if !engines.insert(snapshot.engine.as_str().to_ascii_lowercase()) {
                return Err(InputError::new(
                    &snapshot.source,
                    "",
                    "duplicate engine name",
                ));
            }
            let mut tables = BTreeSet::new();
            for table in &snapshot.tbls.tables {
                if !tables.insert(table.name.clone()) {
                    return Err(InputError::new(
                        &snapshot.source,
                        "/tables",
                        format!("duplicate table {}", table.name),
                    ));
                }
            }
            for (i, relation) in snapshot.tbls.relations.iter().enumerate() {
                for target in [
                    &relation.table,
                    relation.parent_table.as_ref().unwrap_or(&relation.table),
                ] {
                    if !tables.contains(target) {
                        return Err(InputError::new(
                            &snapshot.source,
                            format!("/relations/{i}"),
                            format!("relation references unknown table {target}"),
                        ));
                    }
                }
            }
        }
        if let Some(membership) = &db.membership {
            for (i, table) in membership.shared.iter().enumerate() {
                for snapshot in &db.engines {
                    let exact = snapshot.tbls.tables.iter().any(|t| t.name == *table);
                    let matches = if exact {
                        1
                    } else {
                        snapshot
                            .tbls
                            .tables
                            .iter()
                            .filter(|t| {
                                t.name
                                    .strip_suffix(table)
                                    .is_some_and(|prefix| prefix.ends_with('.'))
                            })
                            .count()
                    };
                    if matches != 1 {
                        return Err(InputError::new(
                            &snapshot.source,
                            format!("/shared/{i}"),
                            if matches == 0 {
                                format!(
                                    "shared table {table} is missing from engine {}",
                                    snapshot.engine.as_str()
                                )
                            } else {
                                format!("shared table {table} matches multiple schema-qualified tables in engine {}", snapshot.engine.as_str())
                            },
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_keys_round_trip_at_each_supported_tbls_level() {
        let json = r#"{"name":"demo","x_top":{"v":1},"tables":[{"name":"t","type":"table","x_table":1,"columns":[{"name":"c","type":"TEXT","x_column":2}],"indexes":[{"name":"i","table":"t","columns":["c"],"def":"i","x_index":3}],"constraints":[{"name":"pk","type":"PRIMARY KEY","table":"t","columns":["c"],"def":"pk","x_constraint":4}],"triggers":[{"name":"tr","def":"tr","x_trigger":5}]}],"relations":[{"table":"t","parent_table":"t","columns":["c"],"parent_columns":["c"],"def":"r","x_relation":6}]}"#;
        let db = SafeName::parse("demo", &[]).unwrap();
        let engine = SafeName::parse("sqlite", &[]).unwrap();
        let parsed = parse_snapshot(json, &db, &engine).unwrap();
        assert_eq!(parsed.source, "demo/sqlite.tbls.json");
        let encoded = serde_json::to_value(&parsed.tbls).unwrap();
        let again: TblsSchema = serde_json::from_value(encoded.clone()).unwrap();
        let round = serde_json::to_value(again).unwrap();
        for path in [
            "/x_top",
            "/tables/0/x_table",
            "/tables/0/columns/0/x_column",
            "/tables/0/indexes/0/x_index",
            "/tables/0/constraints/0/x_constraint",
            "/tables/0/triggers/0/x_trigger",
            "/relations/0/x_relation",
        ] {
            assert_eq!(encoded.pointer(path), round.pointer(path), "{path}");
        }
    }

    #[test]
    fn serde_failures_report_json_pointer_keys() {
        let database = SafeName::parse("demo", &[]).unwrap();
        let engine = SafeName::parse("sqlite", &[]).unwrap();
        let error = parse_snapshot(r#"{"tables":[{"name":17}]}"#, &database, &engine).unwrap_err();
        assert_eq!(error.file, "demo/sqlite.tbls.json");
        assert_eq!(error.key, "/tables/0/name");
    }
}
