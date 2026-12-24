#![cfg(feature = "render")]

use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn snapshots(root: &Path, before: Value, after: Value) -> (std::path::PathBuf, std::path::PathBuf) {
    let old = root.join("old");
    let new = root.join("new");
    fs::create_dir_all(old.join("demo")).unwrap();
    fs::create_dir_all(new.join("demo")).unwrap();
    fs::write(old.join("demo/sqlite.tbls.json"), before.to_string()).unwrap();
    fs::write(new.join("demo/sqlite.tbls.json"), after.to_string()).unwrap();
    (old, new)
}

fn model(kind: &str) -> Value {
    json!({"name":"demo","tables":[{"name":"widgets","type":"table","columns":[{"name":"id","type":kind,"nullable":true}]}]})
}

fn run(old: &Path, new: &Path, fail_on: Option<&str>) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_docli"));
    command
        .args(["diff", "--kind", "schema", "--old"])
        .arg(old)
        .arg("--new")
        .arg(new);
    if let Some(value) = fail_on {
        command.args(["--fail-on", value]);
    }
    command.arg("--json").output().unwrap()
}

fn envelope(output: &std::process::Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!(
            "invalid JSON: {error}; stdout={}",
            String::from_utf8_lossy(&output.stdout)
        )
    })
}

#[test]
fn schema_diff_json_is_root_independent() {
    let temp = tempfile::tempdir().unwrap();
    let first = snapshots(&temp.path().join("root-one"), model("int"), model("text"));
    let second = snapshots(&temp.path().join("root-two"), model("int"), model("text"));
    let a = run(&first.0, &first.1, None);
    let b = run(&second.0, &second.1, None);
    assert!(a.status.success());
    assert!(b.status.success());
    assert_eq!(a.stdout, b.stdout);
    assert!(!String::from_utf8_lossy(&a.stdout).contains(temp.path().to_str().unwrap()));
    let result = envelope(&a);
    assert_eq!(result["data"]["old"], "old");
    assert_eq!(result["data"]["new"], "new");
    assert_eq!(
        result["data"]["changes"][0]["rule"],
        "SCHEMA.COLUMN.TYPE_CHANGED"
    );
}

#[test]
fn breaking_and_unknown_compatibility_gates_use_the_report_summary() {
    let temp = tempfile::tempdir().unwrap();
    let nullable = json!({"name":"demo","tables":[{"name":"widgets","type":"table","columns":[{"name":"id","type":"int","nullable":true}]}]});
    let required = json!({"name":"demo","tables":[{"name":"widgets","type":"table","columns":[{"name":"id","type":"int","nullable":false}]}]});
    let breaking = snapshots(&temp.path().join("breaking"), nullable, required);
    for gate in ["breaking", "unknown"] {
        let output = run(&breaking.0, &breaking.1, Some(gate));
        assert_eq!(output.status.code(), Some(2));
        let result = envelope(&output);
        assert_eq!(
            result["error"]["code"], "DOCLI.DIFF_GATE_FAILED",
            "{result}"
        );
        assert_eq!(result["error"]["details"]["summary"]["breaking"], 1);
        assert_eq!(
            result["error"]["details"]["report"]["changes"][0]["compatibility"],
            "breaking"
        );
    }

    let unknown = snapshots(&temp.path().join("unknown"), model("int"), model("text"));
    let breaking_gate = run(&unknown.0, &unknown.1, Some("breaking"));
    assert!(breaking_gate.status.success());
    assert_eq!(envelope(&breaking_gate)["data"]["summary"]["unknown"], 1);
    let unknown_gate = run(&unknown.0, &unknown.1, Some("unknown"));
    assert_eq!(unknown_gate.status.code(), Some(2));
    assert_eq!(
        envelope(&unknown_gate)["error"]["code"],
        "DOCLI.DIFF_GATE_FAILED"
    );
}

#[test]
fn atm_core_v1_2_to_v1_7_2_has_pinned_schema_diff_summary() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/schema/atm-core");
    let output = run(&root.join("v1.2.0"), &root.join("v1.7.2"), None);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let result = envelope(&output);
    assert_eq!(result["data"]["summary"]["breaking"], 13);
    assert_eq!(result["data"]["summary"]["unknown"], 1);
    assert_eq!(result["data"]["summary"]["compatible"], 51);
    assert_eq!(result["data"]["changes"].as_array().unwrap().len(), 65);
}
