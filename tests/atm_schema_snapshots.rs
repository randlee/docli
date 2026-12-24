//! Contract checks on real tbls output generated from atm-core release tags.
use std::collections::BTreeSet;
use std::path::Path;

fn snapshot(tag: &str) -> serde_json::Value {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/schema/atm-core")
        .join(tag)
        .join("mail/sqlite.tbls.json");
    let text = std::fs::read_to_string(path).expect("committed snapshot");
    assert!(
        !text.contains("/docli-atm-schema."),
        "temporary path leaked into snapshot"
    );
    serde_json::from_str(&text).expect("valid tbls JSON")
}

fn table_names(value: &serde_json::Value) -> BTreeSet<&str> {
    value["tables"]
        .as_array()
        .expect("tables array")
        .iter()
        .map(|table| table["name"].as_str().expect("table name"))
        .collect()
}

#[test]
fn historical_snapshots_are_sqlite_and_show_known_table_transitions() {
    for tag in [
        "v1.2.0", "v1.2.2", "v1.4.2", "v1.5.0", "v1.6.0", "v1.7.0", "v1.7.2",
    ] {
        let doc = snapshot(tag);
        assert_eq!(doc["name"], "mail", "{tag}");
        assert_eq!(doc["driver"]["name"], "sqlite", "{tag}");
        let tables = doc["tables"].as_array().unwrap();
        assert_eq!(
            tables.len(),
            table_names(&doc).len(),
            "duplicate tables in {tag}"
        );
    }
    assert!(table_names(&snapshot("v1.2.0")).contains("tasks"));
    assert!(!table_names(&snapshot("v1.2.2")).contains("tasks"));
    assert!(table_names(&snapshot("v1.6.0")).contains("tasks"));
    assert!(table_names(&snapshot("v1.7.0")).contains("atm_storage_schema_version"));
    let earlier = snapshot("v1.2.2");
    let later = snapshot("v1.4.2");
    for name in ["daemon_remote_replay_states", "mail_ingest_replay_states"] {
        assert!(table_names(&earlier).contains(name), "{name} before");
        assert!(!table_names(&later).contains(name), "{name} after");
    }
}
