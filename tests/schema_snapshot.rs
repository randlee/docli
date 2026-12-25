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
    {
        let mut request = GenerateRequest::new(vec![]);
        request.html_dir = Some(out.to_path_buf());
        request.html_file = None;
        request.up_href = None;
        request.up_label = None;
        request.no_up_link = false;
        request.preview = false;
        request.template = None;
        request.theme = None;
        request.markdown = None;
        request.index_name = None;
        request.index_title = None;
        request.no_index = false;
        request.cross_links = false;
        request.error_catalogs = vec![];
        request.error_overlays = vec![];
        request.error_catalog_dir = None;
        request.schema_dir = Some(dir);
        request.schema_files = vec![];
        request.schema_membership = membership;
        request.schema_history = Vec::new();
        request.schema_label = None;
        request.strict_links = false;
        request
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
fn sc_runtime_snapshots_and_membership_render_schema_pages() {
    let temp = tempfile::tempdir().unwrap();
    let dir = copy_widgets(temp.path());
    let result = run(
        temp.path().join("out").as_path(),
        dir.clone(),
        Some(dir.join("widgets/membership.toml")),
    );
    assert!(result.ok, "{:?}", result.error);
    let data = result.data.unwrap();
    assert!(data
        .outputs
        .iter()
        .any(|p| p.path.ends_with("schema/index.html")));
    assert!(data
        .outputs
        .iter()
        .any(|p| p.path.ends_with("schema/widgets/widgets.html")));
    assert!(data.ignored.iter().any(|p| p.ends_with(".tbls.yml")));
    assert!(!temp.path().join("out/index.html").exists());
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
    assert!(result
        .data
        .unwrap()
        .outputs
        .iter()
        .any(|p| p.path.ends_with("schema/synthetic/parents.html")));
}

#[test]
fn malformed_schema_and_relation_rejections_report_details_and_write_nothing() {
    for (fixture, key, detail) in [
        ("missing-required", "/tables/0/indexes/0", "columns"),
        (
            "unknown-relation",
            "/relations/0",
            "relation references unknown table",
        ),
        ("duplicate-table", "/tables", "duplicate table"),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let dir = temp.path().join("schema");
        fs::create_dir_all(dir.join("synthetic")).unwrap();
        fs::copy(
            fixtures().join(format!("synthetic/{fixture}.json")),
            dir.join("synthetic/sqlite.tbls.json"),
        )
        .unwrap();
        let result = run(temp.path().join("out").as_path(), dir.clone(), None);
        assert!(!result.ok, "{fixture}");
        let err = result.error.unwrap();
        assert_eq!(err.code.as_str(), "DOCLI.INPUT_INVALID");
        assert_eq!(err.details["file"], "synthetic/sqlite.tbls.json");
        assert_eq!(err.details["key"], key);
        assert!(
            err.details["detail"].as_str().unwrap().contains(detail),
            "{fixture}: {}",
            err.details["detail"]
        );
        assert_eq!(err.details["cause"], err.details["detail"]);
        assert!(!temp.path().join("out").exists());
    }
}

#[test]
fn json_schema_rejects_driver_dict_value_that_serde_accepts() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("schema/synthetic");
    fs::create_dir_all(&db).unwrap();
    fs::copy(
        fixtures().join("synthetic/jsonschema-only.json"),
        db.join("sqlite.tbls.json"),
    )
    .unwrap();
    let result = run(
        temp.path().join("out").as_path(),
        temp.path().join("schema"),
        None,
    );
    assert!(!result.ok);
    let error = result.error.unwrap();
    assert_eq!(error.code.as_str(), "DOCLI.INPUT_INVALID");
    assert_eq!(error.details["key"], "/driver/meta/dict/a");
    assert_eq!(error.details["detail"], "1 is not of type \"string\"");
    assert_eq!(error.details["cause"], error.details["detail"]);
    assert!(!temp.path().join("out").exists());
}

#[test]
fn empty_schema_directory_is_input_invalid_without_writes() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema");
    fs::create_dir(&dir).unwrap();
    let result = run(temp.path().join("out").as_path(), dir, None);
    assert!(!result.ok);
    assert_eq!(
        result.error.as_ref().unwrap().code.as_str(),
        "DOCLI.INPUT_INVALID"
    );
    assert_eq!(
        result.error.unwrap().details["detail"],
        "no tbls JSON snapshots found"
    );
    assert!(!temp.path().join("out").exists());
}

#[test]
fn conflicting_schema_sources_and_membership_without_schema_are_usage_errors() {
    let temp = tempfile::tempdir().unwrap();
    let mut req = request(
        temp.path().join("out").as_path(),
        copy_widgets(temp.path()),
        None,
    );
    req.schema_files.push((
        "demo".into(),
        "sqlite".into(),
        fixtures().join("synthetic/sqlite.tbls.json"),
    ));
    let conflict = generate(req.clone());
    assert!(!conflict.ok);
    assert_eq!(conflict.error.unwrap().code.as_str(), "DOCLI.USAGE");

    req.schema_dir = None;
    req.schema_files.clear();
    req.schema_membership = Some(temp.path().join("membership.toml"));
    let membership = generate(req);
    assert!(!membership.ok);
    assert_eq!(membership.error.unwrap().code.as_str(), "DOCLI.USAGE");
    assert!(!temp.path().join("out").exists());
}

#[test]
fn malformed_schema_flag_spec_is_usage_error() {
    use std::process::{Command, Stdio};
    let output = Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(["generate", "--schema", "malformed", "--json"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(!output.status.success());
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(envelope["error"]["code"], "DOCLI.USAGE");
}

#[test]
fn schema_directory_name_rules_are_checked_before_writes() {
    for name in ["changes", "Changes", "con", "a..b"] {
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
fn hostile_engine_directory_name_is_rejected_before_writes() {
    let temp = tempfile::tempdir().unwrap();
    let db = temp.path().join("schema/demo");
    fs::create_dir_all(&db).unwrap();
    fs::copy(
        fixtures().join("synthetic/sqlite.tbls.json"),
        db.join("a..b.tbls.json"),
    )
    .unwrap();
    let result = run(
        temp.path().join("out").as_path(),
        temp.path().join("schema"),
        None,
    );
    assert!(!result.ok);
    assert_eq!(result.error.unwrap().code.as_str(), "DOCLI.INPUT_INVALID");
    assert!(!temp.path().join("out").exists());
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
    for database in ["../x", "a/b", "a.", "<script>"] {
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
    req.schema_files = vec![(
        "db".into(),
        "<script>".into(),
        fixtures().join("synthetic/sqlite.tbls.json"),
    )];
    let result = generate(req);
    assert_eq!(result.error.unwrap().code.as_str(), "DOCLI.USAGE");
    assert!(!temp.path().join("out").exists());
}

#[test]
fn exact_membership_name_wins_over_qualified_match_and_engine_only_tables_are_allowed() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema/demo");
    fs::create_dir_all(&dir).unwrap();
    let snapshot = serde_json::json!({"name":"demo","tables":[
        {"name":"widgets","type":"table","columns":[]},
        {"name":"public.widgets","type":"table","columns":[]},
        {"name":"engine_only","type":"table","columns":[]}
    ]});
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&snapshot).unwrap(),
    )
    .unwrap();
    let membership = temp.path().join("membership.toml");
    fs::write(&membership, "shared = [\"widgets\"]\n").unwrap();
    let result = run(
        temp.path().join("out").as_path(),
        temp.path().join("schema"),
        Some(membership),
    );
    assert!(result.ok, "{:?}", result.error);
    assert!(temp.path().join("out/schema/index.html").exists());
}

#[test]
fn unique_qualified_membership_match_is_allowed_with_engine_only_tables() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema/demo");
    fs::create_dir_all(&dir).unwrap();
    let snapshot = serde_json::json!({"name":"demo","tables":[
        {"name":"public.widgets","type":"table","columns":[]},
        {"name":"engine_only","type":"table","columns":[]}
    ]});
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&snapshot).unwrap(),
    )
    .unwrap();
    let membership = temp.path().join("membership.toml");
    fs::write(&membership, "shared = [\"widgets\"]\n").unwrap();
    let result = run(
        temp.path().join("out").as_path(),
        temp.path().join("schema"),
        Some(membership),
    );
    assert!(result.ok, "{:?}", result.error);
    assert!(temp.path().join("out/schema/index.html").exists());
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
        .arg("--html")
        .arg(temp.path().join("cli-out"))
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
    assert!(envelope["data"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["kind"] == "schema-index"));
    assert!(!temp.path().join("cli-out/index.html").exists());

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
    let outputs = result.data.unwrap().outputs;
    assert!(outputs.iter().any(|p| p.kind == "schema-index"));
    assert!(outputs.iter().any(|p| p.kind == "error-index"));
    assert!(!temp.path().join("out/index.html").exists());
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

fn embedded_data(html: &str) -> Value {
    let start = html
        .find("<script id=\"docli-data\" type=\"application/json\">")
        .unwrap()
        + "<script id=\"docli-data\" type=\"application/json\">".len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

#[test]
fn schema_pages_group_engines_and_are_independent_of_input_paths() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut pages = Vec::new();
    for temp in [&a, &b] {
        let dir = copy_widgets(temp.path());
        let out = temp.path().join("out");
        let result = run(&out, dir.clone(), Some(dir.join("widgets/membership.toml")));
        assert!(result.ok, "{:?}", result.error);
        let response = result.data.unwrap();
        assert_eq!(
            response.schema.unwrap(),
            serde_json::json!({"databases": 1, "tables": 1, "engines": 3})
        );
        assert_eq!(response.outputs.len(), 2);
        let mut files = Vec::new();
        for report in response.outputs {
            let content = fs::read(&report.path).unwrap();
            assert_eq!(report.bytes, content.len() as u64);
            use sha2::{Digest, Sha256};
            assert_eq!(report.sha256, format!("{:x}", Sha256::digest(&content)));
            assert!(!String::from_utf8_lossy(&content).contains(temp.path().to_str().unwrap()));
            files.push((
                report.path.strip_prefix(&out).unwrap().to_path_buf(),
                content,
            ));
        }
        pages.push(files);
        let html = fs::read_to_string(out.join("schema/widgets/widgets.html")).unwrap();
        assert_eq!(html.matches("role=\"tab\"").count(), 3);
        assert_eq!(
            embedded_data(&html)["hrefs"]["widgets"]["widgets"],
            "widgets/widgets.html"
        );
        assert!(fs::read_to_string(out.join("schema/index.html"))
            .unwrap()
            .contains("shared"));
    }
    assert_eq!(pages[0], pages[1]);
}

#[test]
fn schema_pages_render_relations_and_details() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema");
    fs::create_dir_all(dir.join("synthetic")).unwrap();
    fs::copy(
        fixtures().join("synthetic/sqlite.tbls.json"),
        dir.join("synthetic/sqlite.tbls.json"),
    )
    .unwrap();
    let out = temp.path().join("out");
    let result = run(&out, dir, None);
    assert!(result.ok, "{:?}", result.error);
    let parent = fs::read_to_string(out.join("schema/synthetic/parents.html")).unwrap();
    let child = fs::read_to_string(out.join("schema/synthetic/children.html")).unwrap();
    assert!(parent.contains("incoming: <a href=\"children.html\">"));
    assert!(child.contains("outgoing: <a href=\"parents.html\">"));
    for text in ["parents_pk", "parents_touch", "PRIMARY KEY", "PK"] {
        assert!(parent.contains(text), "{text}");
    }
}

#[test]
fn schema_pages_escape_hostile_snapshot_values() {
    let hostile = "</script><script>window.__x=1</script><img onerror=alert(1)>&\"\u{2028}";
    let mut raw: Value = serde_json::from_str(
        &fs::read_to_string(fixtures().join("hostile/sqlite.tbls.json")).unwrap(),
    )
    .unwrap();
    raw["tables"][0]["x_both_separators"] = serde_json::json!("<>&\u{2028}\u{2029}");
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema");
    fs::create_dir_all(dir.join("synthetic")).unwrap();
    fs::write(
        dir.join("synthetic/sqlite.tbls.json"),
        serde_json::to_vec(&raw).unwrap(),
    )
    .unwrap();
    let out = temp.path().join("out");
    let result = run(&out, dir, None);
    assert!(result.ok, "{:?}", result.error);
    for report in result.data.unwrap().outputs {
        let html = fs::read_to_string(report.path).unwrap();
        assert_eq!(html.matches("</script").count(), 2);
        assert!(!html.contains(hostile));
        assert!(!html.contains("<img onerror"));
        let body = html
            .split("<script id=\"docli-data\" type=\"application/json\">")
            .nth(1)
            .unwrap()
            .split("</script>")
            .next()
            .unwrap();
        for raw in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
            assert!(!body.contains(raw), "raw character in embedded schema JSON");
        }
        assert!(body.contains("\\u2028") && body.contains("\\u2029"));

        assert_eq!(
            embedded_data(&html)["databases"][0]["engines"][0]["tbls"]["tables"][0]["name"],
            hostile
        );
    }
}

#[test]
fn schema_directory_slug_collision_is_rejected_before_writes() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema");
    for name in ["a_b", "a-b"] {
        fs::create_dir_all(dir.join(name)).unwrap();
        fs::copy(
            fixtures().join("synthetic/sqlite.tbls.json"),
            dir.join(name).join("sqlite.tbls.json"),
        )
        .unwrap();
    }
    let out = temp.path().join("out");
    let result = run(&out, dir, None);
    let error = result.error.unwrap();
    assert_eq!(error.code.as_str(), "DOCLI.INPUT_INVALID");
    assert_eq!(error.details["file"], "a_b/sqlite.tbls.json");
    assert_eq!(
        error.details["detail"],
        r#"databases "a-b" and "a_b" both map to directory "a-b""#
    );
    assert!(!out.exists());
}

#[test]
fn schema_filenames_and_href_mapping_share_collision_rules() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema/db");
    fs::create_dir_all(&dir).unwrap();
    let tables: Vec<_> = ["Users", "users", "index", "!!!", "con"]
        .into_iter()
        .map(|name| serde_json::json!({"name": name, "type": "table", "columns": []}))
        .collect();
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&serde_json::json!({"name":"db", "tables":tables})).unwrap(),
    )
    .unwrap();
    let out = temp.path().join("out");
    let result = run(&out, temp.path().join("schema"), None);
    assert!(result.ok, "{:?}", result.error);
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    let json = embedded_data(&index);
    let links = json["hrefs"]["db"].as_object().unwrap();
    assert_eq!(links["Users"], "db/users.html");
    assert_eq!(links["users"], "db/users-2.html");
    assert_eq!(links["index"], "db/index-2.html");
    assert_eq!(links["con"], "db/con-2.html");
    assert!(links["!!!"].as_str().unwrap().starts_with("db/t-"));
    for href in links.values() {
        let href = href.as_str().unwrap();
        assert!(out.join("schema").join(href).is_file());
        assert!(index.contains(&format!("href=\"{href}\"")));
    }
}

#[test]
fn mixed_schema_inputs_only_add_reference_navigation() {
    let temp = tempfile::tempdir().unwrap();
    let dir = copy_widgets(temp.path());
    let model = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/contract/model.json");
    let mut plain = request(&temp.path().join("plain"), dir.clone(), None);
    plain.schema_dir = None;
    plain
        .inputs
        .push(docli::ops::InputSource::File(model.clone()));
    let mut mixed = request(
        &temp.path().join("mixed"),
        dir.clone(),
        Some(dir.join("widgets/membership.toml")),
    );
    mixed.inputs.push(docli::ops::InputSource::File(model));
    for req in [plain, mixed] {
        let result = generate(req);
        assert!(result.ok, "{:?}", result.error);
    }
    let plain = fs::read_to_string(temp.path().join("plain/index.html")).unwrap();
    let mixed = fs::read_to_string(temp.path().join("mixed/index.html")).unwrap();
    assert_eq!(embedded_data(&plain), embedded_data(&mixed));
    let added_nav =
        "<nav aria-label=\"References\"><a href=\"schema/index.html\">Schemas</a> </nav>";
    assert!(mixed.contains(added_nav));
    assert_eq!(plain, mixed.replacen(added_nav, "", 1));
}

#[test]
fn self_referential_relation_is_both_incoming_and_outgoing() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("schema/db");
    fs::create_dir_all(&dir).unwrap();
    let raw = serde_json::json!({"name":"db","tables":[{"name":"node","type":"table","columns":[{"name":"id","type":"integer","nullable":false}]}],"relations":[{"table":"node","parent_table":"node","columns":[],"parent_columns":[],"def":"node.parent = node.id"}]});
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&raw).unwrap(),
    )
    .unwrap();
    let out = temp.path().join("out");
    let result = run(&out, temp.path().join("schema"), None);
    assert!(result.ok, "{:?}", result.error);
    let html = fs::read_to_string(out.join("schema/db/node.html")).unwrap();
    assert!(html.contains("outgoing: <a href=\"node.html\">node</a>"));
    assert!(html.contains("incoming: <a href=\"node.html\">node</a>"));
}

#[test]
fn public_diff_rejects_duplicate_tables_and_safe_name_validates() {
    use docli::schema_snapshot::{SafeName, SchemaSet};
    assert!(SafeName::new("normal-name").is_ok());
    assert!(SafeName::new("CON").is_err());
    assert!(SafeName::new("../bad").is_err());
    let set: SchemaSet = serde_json::from_value(serde_json::json!({"databases":[{"name":"demo", "engines":[{"engine":"sqlite", "source":"demo/sqlite.tbls.json", "tbls":{"tables":[{"name":"duplicate"}, {"name":"duplicate"}]}}]}]})).unwrap();
    let err = docli::diff::diff_schema(&set, &set, "old", "new").unwrap_err();
    assert!(err.detail.contains("duplicate table duplicate"));
    let reserved: SchemaSet =
        serde_json::from_value(serde_json::json!({"databases":[{"name":"index", "engines":[]}]}))
            .unwrap();
    assert!(docli::diff::diff_schema(&reserved, &reserved, "old", "new")
        .unwrap_err()
        .detail
        .contains("reserved database"));
}

#[test]
fn error_catalog_render_error_converts_to_box_error() -> Result<(), Box<dyn std::error::Error>> {
    let pages = docli::render::error_catalog::render_pages(&[])?;
    assert!(pages.is_empty());
    Ok(())
}

#[test]
fn request_constructor_and_warning_constructor_use_defaults() {
    use docli::ops::{GenerateRequest, InputSource, SchemaWarning, SchemaWarningCode};
    let request = GenerateRequest::new(vec![InputSource::Stdin]);
    assert_eq!(request.inputs.len(), 1);
    assert!(request.html_dir.is_none() && request.schema_files.is_empty() && !request.strict_links);
    assert!(GenerateRequest::default().inputs.is_empty());
    let warning = SchemaWarning::new(
        SchemaWarningCode::Definition,
        "demo/sqlite.tbls.json".into(),
        Some("items".into()),
        "table.def".into(),
    );
    assert_eq!(warning.fix, warning.code.fix());
}

#[test]
fn duplicate_error_codes_are_rejected_before_rendering() {
    let entry: docli::ErrorCodeSpec =
        serde_json::from_value(serde_json::json!({"code":"DUPLICATE", "meaning":"test"})).unwrap();
    let err = match docli::render::error_catalog::render_pages(&[entry.clone(), entry]) {
        Ok(_) => panic!("duplicate accepted"),
        Err(error) => error,
    };
    assert_eq!(err.code, docli::contract::ErrorCode::InputInvalid);
    assert!(err.details["detail"]
        .as_str()
        .unwrap()
        .contains("duplicate error code"));
}

#[test]
fn invalid_diff_gate_is_rejected_before_reading_inputs() {
    let result = docli::ops::diff_schema_dirs(
        std::path::Path::new("missing-old"),
        std::path::Path::new("missing-new"),
        Some("invalid"),
    );
    let err = result.error.unwrap();
    assert_eq!(err.code, docli::contract::ErrorCode::Usage);
    assert!(err.suggested_action.contains("unknown --fail-on"));
}

#[test]
fn diff_report_exposes_read_only_derived_summary() {
    let empty = docli::schema_snapshot::SchemaSet::new(Vec::new());
    let report = docli::diff::diff_schema(&empty, &empty, "before", "after").unwrap();
    assert_eq!(report.old(), "before");
    assert_eq!(report.new_label(), "after");
    assert!(report.changes().is_empty());
    assert_eq!(report.summary().breaking, 0);
    assert_eq!(report.summary().compatible, 0);
    assert_eq!(report.summary().unknown, 0);
}
