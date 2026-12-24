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

fn cli_command() -> Command {
    Command::new(env!("CARGO_BIN_EXE_docli"))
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
    // Relative to the QA-2 18/0/52 pin, pairing the team_roster 1:1 CHECK
    // edit replaces one breaking add and one compatible removal with one
    // unknown modification: -1 breaking, +1 unknown, -1 compatible, -1 total.
    assert_eq!(result["data"]["summary"]["breaking"], 17);
    assert_eq!(result["data"]["summary"]["unknown"], 1);
    assert_eq!(result["data"]["summary"]["compatible"], 51);
    assert_eq!(result["data"]["changes"].as_array().unwrap().len(), 69);
    let changes = result["data"]["changes"].as_array().unwrap();
    let task_checks = changes
        .iter()
        .filter(|change| {
            change["path"][4] == "tables"
                && change["path"][5] == "tasks"
                && change["path"][6] == "constraints"
                && change["rule"] == "SCHEMA.CONSTRAINT.ADDED"
        })
        .count();
    assert_eq!(task_checks, 5);
    let roster_check_changes = changes
        .iter()
        .filter(|change| {
            change["path"][4] == "tables"
                && change["path"][5] == "team_roster"
                && change["path"][6] == "constraints"
        })
        .map(|change| {
            (
                change["rule"].as_str().unwrap(),
                change["compatibility"].as_str().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        roster_check_changes,
        [("SCHEMA.CONSTRAINT.MODIFIED", "unknown")]
    );
}

#[test]
fn atm_core_team_roster_widening_is_unknown_not_breaking() {
    // Source audit: v1.2.2 allowed four harness strings at
    // crates/atm-storage-rusqlite/src/shared_db.rs:80; v1.4.2 adds hermes and
    // python-graft at the same file's line 72. This widens the CHECK.
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/schema/atm-core");
    let temp = tempfile::tempdir().unwrap();
    let old_dir = temp.path().join("old/mail");
    let new_dir = temp.path().join("new/mail");
    fs::create_dir_all(&old_dir).unwrap();
    fs::create_dir_all(&new_dir).unwrap();

    let read_snapshot = |tag: &str| {
        let path = fixtures.join(tag).join("mail/sqlite.tbls.json");
        serde_json::from_slice::<Value>(&fs::read(path).unwrap()).unwrap()
    };
    let old_snapshot = read_snapshot("v1.2.2");
    let new_roster = read_snapshot("v1.4.2")["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|table| table["name"] == "team_roster")
        .unwrap()
        .clone();
    let mut new_snapshot = old_snapshot.clone();
    let roster_index = new_snapshot["tables"]
        .as_array()
        .unwrap()
        .iter()
        .position(|table| table["name"] == "team_roster")
        .unwrap();
    new_snapshot["tables"][roster_index] = new_roster;
    fs::write(
        old_dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&old_snapshot).unwrap(),
    )
    .unwrap();
    fs::write(
        new_dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&new_snapshot).unwrap(),
    )
    .unwrap();

    let raw = run(&temp.path().join("old"), &temp.path().join("new"), None);
    assert!(
        raw.status.success(),
        "stdout={} stderr={}",
        String::from_utf8_lossy(&raw.stdout),
        String::from_utf8_lossy(&raw.stderr)
    );
    let report = envelope(&raw)["data"].clone();
    assert_eq!(report["summary"]["breaking"], 0);
    assert_eq!(report["summary"]["unknown"], 1);
    assert_eq!(report["changes"].as_array().unwrap().len(), 1);
    assert_eq!(report["changes"][0]["rule"], "SCHEMA.CONSTRAINT.MODIFIED");
    assert_eq!(report["changes"][0]["compatibility"], "unknown");
    assert_eq!(report["changes"][0]["attribute"], "def");

    let breaking_gate = run(
        &temp.path().join("old"),
        &temp.path().join("new"),
        Some("breaking"),
    );
    assert!(breaking_gate.status.success());

    let unknown_gate = run(
        &temp.path().join("old"),
        &temp.path().join("new"),
        Some("unknown"),
    );
    assert_eq!(unknown_gate.status.code(), Some(2));
    assert_eq!(
        envelope(&unknown_gate)["error"]["code"],
        "DOCLI.DIFF_GATE_FAILED"
    );
}

#[test]
fn schema_diff_cli_usage_missing_root_and_human_output_are_contractual() {
    let temp = tempfile::tempdir().unwrap();
    let (old, new) = snapshots(temp.path(), model("int"), model("text"));

    let usage_outputs = [
        {
            let mut command = cli_command();
            command
                .args(["diff", "--old"])
                .arg(&old)
                .args(["--new"])
                .arg(&new)
                .arg("--json");
            command.output().unwrap()
        },
        {
            let mut command = cli_command();
            command
                .args(["diff", "--kind", "foo", "--old"])
                .arg(&old)
                .args(["--new"])
                .arg(&new)
                .arg("--json");
            command.output().unwrap()
        },
        {
            let mut command = cli_command();
            command
                .args(["diff", "--kind", "schema", "--old"])
                .arg(&old)
                .arg("--json");
            command.output().unwrap()
        },
        {
            let mut command = cli_command();
            command
                .args(["diff", "--kind", "schema", "--old"])
                .arg(&old)
                .args(["--new"])
                .arg(&new)
                .args(["--fail-on", "surprise", "--json"]);
            command.output().unwrap()
        },
    ];
    for output in usage_outputs {
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(envelope(&output)["error"]["code"], "DOCLI.USAGE");
    }

    let missing_root = temp.path().join("missing-root");
    let mut command = cli_command();
    let missing_output = command
        .args(["diff", "--kind", "schema", "--old"])
        .arg(&missing_root)
        .args(["--new"])
        .arg(&new)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(missing_output.status.code(), Some(2));
    let missing_result = envelope(&missing_output);
    assert_eq!(missing_result["error"]["code"], "DOCLI.INPUT_INVALID");
    assert_eq!(
        missing_result["error"]["details"]["file"],
        missing_root.to_string_lossy().as_ref()
    );

    let mut command = cli_command();
    let human = command
        .args(["diff", "--kind", "schema", "--old"])
        .arg(&old)
        .args(["--new"])
        .arg(&new)
        .output()
        .unwrap();
    assert!(human.status.success());
    let text = String::from_utf8(human.stdout).unwrap();
    assert!(text.contains("old -> new: 0 breaking, 1 unknown, 0 compatible"));
    assert!(text.contains("Unknown:"));
}

#[test]
fn atm_core_release_pairs_pin_summaries_and_table_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/schema/atm-core");
    // Code evidence: tasks and task_ack_transitions were created at v1.2.0
    // in crates/atm-rusqlite/src/shared_db.rs:70,77 and removed in v1.2.2.
    // The replay tables existed in v1.2.2 at
    // crates/atm-storage-rusqlite/src/shared_db.rs:60,68 and are absent in
    // v1.4.2, whose shared_db.rs proceeds to team_roster at line 68.
    // tasks return in v1.6.0 at crates/atm-storage-rusqlite/src/task_store.rs:17.
    let pairs = [
        (
            "v1.2.0",
            "v1.2.2",
            [2, 0, 0, 2],
            vec![
                ("task_ack_transitions", "SCHEMA.TABLE.REMOVED", "breaking"),
                ("tasks", "SCHEMA.TABLE.REMOVED", "breaking"),
            ],
        ),
        (
            "v1.2.2",
            "v1.4.2",
            [2, 1, 27, 30],
            vec![
                (
                    "daemon_remote_replay_states",
                    "SCHEMA.TABLE.REMOVED",
                    "breaking",
                ),
                ("decomposed_messages", "SCHEMA.TABLE.ADDED", "compatible"),
                (
                    "mail_ingest_replay_states",
                    "SCHEMA.TABLE.REMOVED",
                    "breaking",
                ),
                (
                    "mail_message_search_documents",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                ("mail_messages_fts", "SCHEMA.TABLE.ADDED", "compatible"),
                (
                    "message_template_search_documents",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                ("message_templates", "SCHEMA.TABLE.ADDED", "compatible"),
                ("message_templates_fts", "SCHEMA.TABLE.ADDED", "compatible"),
                ("peer_https_interfaces", "SCHEMA.TABLE.ADDED", "compatible"),
                ("peer_local_certificate", "SCHEMA.TABLE.ADDED", "compatible"),
                ("peer_trusted_peers", "SCHEMA.TABLE.ADDED", "compatible"),
                (
                    "search_projection_schema",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                (
                    "team_nudge_template_overrides",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
            ],
        ),
        (
            "v1.4.2",
            "v1.5.0",
            [0, 0, 4, 4],
            vec![
                (
                    "graft_receiver_endpoints",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                ("mail_seen_watermarks", "SCHEMA.TABLE.ADDED", "compatible"),
            ],
        ),
        (
            "v1.5.0",
            "v1.6.0",
            [0, 0, 6, 6],
            vec![
                ("diagnostic_events", "SCHEMA.TABLE.ADDED", "compatible"),
                ("escalation_recipients", "SCHEMA.TABLE.ADDED", "compatible"),
                ("prompt_handoffs", "SCHEMA.TABLE.ADDED", "compatible"),
                ("task_events", "SCHEMA.TABLE.ADDED", "compatible"),
                ("tasks", "SCHEMA.TABLE.ADDED", "compatible"),
            ],
        ),
        (
            "v1.6.0",
            "v1.7.0",
            [0, 0, 11, 11],
            vec![
                (
                    "atm_storage_schema_version",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                ("cron_delivery_intent", "SCHEMA.TABLE.ADDED", "compatible"),
                ("cron_schedule", "SCHEMA.TABLE.ADDED", "compatible"),
                ("cron_transition_event", "SCHEMA.TABLE.ADDED", "compatible"),
                ("hook_registration", "SCHEMA.TABLE.ADDED", "compatible"),
                (
                    "tool_sender_install_receipt",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                (
                    "tool_sender_nonce_ledger",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                (
                    "tool_sender_peer_binding",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
                ("tool_sender_registry", "SCHEMA.TABLE.ADDED", "compatible"),
                (
                    "tool_sender_runtime_binding",
                    "SCHEMA.TABLE.ADDED",
                    "compatible",
                ),
            ],
        ),
        ("v1.7.0", "v1.7.2", [0, 0, 0, 0], vec![]),
    ];
    for (old, new, [breaking, unknown, compatible, total], expected_tables) in pairs {
        let output = run(&root.join(old), &root.join(new), None);
        assert!(
            output.status.success(),
            "{old}->{new}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let result = envelope(&output);
        assert_eq!(
            result["data"]["summary"]["breaking"], breaking,
            "{old}->{new}"
        );
        assert_eq!(
            result["data"]["summary"]["unknown"], unknown,
            "{old}->{new}"
        );
        assert_eq!(
            result["data"]["summary"]["compatible"], compatible,
            "{old}->{new}"
        );
        assert_eq!(
            result["data"]["changes"].as_array().unwrap().len(),
            total,
            "{old}->{new}"
        );

        let mut tables = result["data"]["changes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|change| {
                change["path"]
                    .as_array()
                    .is_some_and(|path| path.len() == 6 && path[4] == "tables")
            })
            .map(|change| {
                (
                    change["path"][5].as_str().unwrap().to_owned(),
                    change["rule"].as_str().unwrap().to_owned(),
                    change["compatibility"].as_str().unwrap().to_owned(),
                )
            })
            .collect::<Vec<_>>();
        tables.sort();
        let mut expected_tables = expected_tables
            .into_iter()
            .map(|(name, rule, compatibility)| {
                (name.to_owned(), rule.to_owned(), compatibility.to_owned())
            })
            .collect::<Vec<_>>();
        expected_tables.sort();
        assert_eq!(tables, expected_tables, "table changes for {old}->{new}");

        if old == "v1.2.2" && new == "v1.4.2" {
            let roster_check_rules = result["data"]["changes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|change| {
                    change["path"][5] == "team_roster" && change["path"][6] == "constraints"
                })
                .map(|change| {
                    (
                        change["rule"].as_str().unwrap(),
                        change["compatibility"].as_str().unwrap(),
                    )
                })
                .collect::<Vec<_>>();
            assert_eq!(
                roster_check_rules,
                [("SCHEMA.CONSTRAINT.MODIFIED", "unknown")]
            );
        }
        if old == "v1.5.0" && new == "v1.6.0" {
            let removed_unnamed = result["data"]["changes"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|change| {
                    change["path"][5] == "team_nudge_template_overrides"
                        && change["rule"] == "SCHEMA.CONSTRAINT.REMOVED"
                })
                .count();
            assert_eq!(removed_unnamed, 1);
        }
    }
}
