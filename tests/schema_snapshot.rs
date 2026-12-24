#![cfg(feature = "render")]
use docli::ops::{generate, GenerateRequest};
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/schema")
}
fn copy_widgets(root: &Path) -> PathBuf {
    let dir = root.join("schema");
    fs::create_dir_all(dir.join("widgets")).unwrap();
    for name in [
        "sqlite.tbls.json",
        "postgres.tbls.json",
        "mysql.tbls.json",
        ".tbls.yml",
        "membership.toml",
    ] {
        fs::copy(
            fixtures().join("widgets").join(name),
            dir.join("widgets").join(name),
        )
        .unwrap();
    }
    dir
}

fn request(out: &Path, dir: PathBuf, membership: Option<PathBuf>) -> GenerateRequest {
    GenerateRequest {
        inputs: vec![],
        html_dir: Some(out.to_path_buf()),
        html_file: None,
        up_href: None,
        up_label: None,
        no_up_link: false,
        preview: false,
        template: None,
        theme: None,
        markdown: None,
        index_name: None,
        index_title: None,
        no_index: false,
        cross_links: false,
        error_catalogs: vec![],
        error_overlays: vec![],
        error_catalog_dir: None,
        schema_dir: Some(dir),
        schema_files: vec![],
        schema_membership: membership,
        strict_links: false,
    }
}
fn run(
    out: &Path,
    dir: PathBuf,
    membership: Option<PathBuf>,
) -> docli::contract::Envelope<docli::ops::GenerateResponse> {
    generate(request(out, dir, membership))
}

#[test]
fn sc_runtime_snapshots_and_membership_validate_without_writing() {
    let temp = tempfile::tempdir().unwrap();
    let dir = copy_widgets(temp.path());
    let result = run(
        temp.path().join("out").as_path(),
        dir.clone(),
        Some(dir.join("widgets/membership.toml")),
    );
    assert!(result.ok, "{:?}", result.error);
    let data = result.data.unwrap();
    assert!(data.outputs.is_empty());
    assert!(data.ignored.iter().any(|p| p.ends_with(".tbls.yml")));
    assert!(!temp.path().join("out").exists());
}

#[test]
fn unknown_fields_at_every_tbls_level_survive_value_round_trip() {
    let raw: Value = serde_json::from_str(
        &fs::read_to_string(fixtures().join("synthetic/sqlite.tbls.json")).unwrap(),
    )
    .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema");
    fs::create_dir_all(dir.join("synthetic")).unwrap();
    fs::write(
        dir.join("synthetic/sqlite.tbls.json"),
        serde_json::to_vec(&raw).unwrap(),
    )
    .unwrap();
    let result = run(temp.path().join("out").as_path(), dir, None);
    assert!(result.ok, "{:?}", result.error);
    assert!(result.data.unwrap().outputs.is_empty());
}

#[test]
fn malformed_schema_and_relation_rejections_report_details_and_write_nothing() {
    for fixture in ["missing-required", "unknown-relation", "duplicate-table"] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("schema");
        fs::create_dir_all(dir.join("synthetic")).unwrap();
        fs::copy(
            fixtures().join(format!("synthetic/{fixture}.json")),
            dir.join("synthetic/sqlite.tbls.json"),
        )
        .unwrap();
        let result = run(temp.path().join("out").as_path(), dir, None);
        assert!(!result.ok, "{fixture}");
        let err = result.error.unwrap();
        assert_eq!(err.code.as_str(), "DOCLI.INPUT_INVALID");
        assert!(err.details.get("file").is_some());
        assert!(err.details.get("key").is_some());
        assert!(err.details.get("detail").is_some());
        assert!(!temp.path().join("out").exists());
    }
}

#[test]
fn schema_directory_name_rules_are_checked_before_writes() {
    for name in ["changes", "Changes", "con", "a."] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("schema").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::copy(
            fixtures().join("synthetic/sqlite.tbls.json"),
            dir.join("sqlite.tbls.json"),
        )
        .unwrap();
        let result = run(
            temp.path().join("out").as_path(),
            temp.path().join("schema"),
            None,
        );
        assert!(!result.ok, "{name}");
        assert_eq!(result.error.unwrap().code.as_str(), "DOCLI.INPUT_INVALID");
        assert!(!temp.path().join("out").exists());
    }
}

#[test]
fn explicit_database_names_are_unique_case_insensitively() {
    let temp = tempfile::tempdir().unwrap();
    let mut req = request(
        temp.path().join("out").as_path(),
        temp.path().join("unused"),
        None,
    );
    req.schema_dir = None;
    let file = fixtures().join("synthetic/sqlite.tbls.json");
    req.schema_files = vec![
        ("Mail".into(), "sqlite".into(), file.clone()),
        ("mail".into(), "postgres".into(), file),
    ];
    let result = generate(req);
    assert!(!result.ok);
    assert_eq!(
        result.error.unwrap().details["detail"],
        "duplicate database name"
    );
    assert!(!temp.path().join("out").exists());
}

#[test]
fn unsafe_explicit_schema_names_are_usage_errors() {
    let temp = tempfile::tempdir().unwrap();
    let mut req = request(
        temp.path().join("out").as_path(),
        temp.path().join("unused"),
        None,
    );
    req.schema_dir = None;
    for database in ["../x", "a/b"] {
        req.schema_files = vec![(
            database.into(),
            "sqlite".into(),
            fixtures().join("synthetic/sqlite.tbls.json"),
        )];
        let result = generate(req.clone());
        assert!(!result.ok);
        assert_eq!(result.error.unwrap().code.as_str(), "DOCLI.USAGE");
        assert!(!temp.path().join("out").exists());
    }
}

#[test]
fn schema_only_cli_does_not_read_closed_stdin_and_schema_plus_catalog_writes_no_cli_page() {
    use std::process::{Command, Stdio};
    let temp = tempfile::tempdir().unwrap();
    let schema_root = copy_widgets(temp.path());
    let output = Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(["generate", "--schema-dir"])
        .arg(&schema_root)
        .arg("--schema-membership")
        .arg(schema_root.join("widgets/membership.toml"))
        .arg("--json")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(envelope["ok"].as_bool().unwrap());
    assert!(envelope["data"]["outputs"].as_array().unwrap().is_empty());

    let mut req = request(
        temp.path().join("out").as_path(),
        schema_root.clone(),
        Some(schema_root.join("widgets/membership.toml")),
    );
    req.error_catalogs.push(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/error-catalog/catalog.sample.json"),
    );
    let result = generate(req);
    assert!(result.ok, "{:?}", result.error);
    assert!(result.data.unwrap().outputs.is_empty());
    assert!(!temp.path().join("out").exists());
}

#[test]
fn membership_rejects_missing_and_ambiguous_schema_qualified_matches() {
    for (tables, expected) in [
        (vec!["widgets"], "shared table absent is missing"),
        (
            vec!["one.widgets", "two.widgets"],
            "matches multiple schema-qualified tables",
        ),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("schema");
        let db = dir.join("demo");
        fs::create_dir_all(&db).unwrap();
        let snapshot = serde_json::json!({"name":"demo","tables":tables.iter().map(|name| serde_json::json!({"name":name,"type":"table","columns":[]})).collect::<Vec<_>>()});
        fs::write(
            db.join("sqlite.tbls.json"),
            serde_json::to_vec(&snapshot).unwrap(),
        )
        .unwrap();
        let membership = temp.path().join("membership.toml");
        let shared = if expected.starts_with("shared") {
            "absent"
        } else {
            "widgets"
        };
        fs::write(&membership, format!("shared = [\"{shared}\"]\n")).unwrap();
        let result = run(temp.path().join("out").as_path(), dir, Some(membership));
        assert!(!result.ok);
        let detail = result.error.unwrap().details["detail"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(
            detail.contains(expected),
            "expected {expected:?}, got {detail:?}"
        );
        assert!(!temp.path().join("out").exists());
    }
}
