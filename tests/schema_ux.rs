#![cfg(feature = "render")]
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
fn table(name: &str) -> Value {
    json!({"name":name,"type":"table","columns":[{"name":"id","type":"integer","nullable":false,"comment":"identifier"}],"comment":"table description","def":"CREATE TABLE x(id INTEGER)"})
}
fn snapshot(root: &Path, tables: Value, relations: Value) -> PathBuf {
    let dir = root.join("demo");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&json!({"name":"demo","tables":tables,"relations":relations})).unwrap(),
    )
    .unwrap();
    root.to_owned()
}
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(args)
        .output()
        .unwrap()
}
fn envelope(out: &Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap()
}
fn relation(child: &str, parent: &str) -> Value {
    json!({"table":child,"columns":["id"],"parent_table":parent,"parent_columns":["id"],"def":"FOREIGN KEY(id)"})
}
#[test]
fn selected_theme_reaches_cli_schema_and_error_pages() {
    let tmp = tempfile::tempdir().unwrap();
    let root = snapshot(
        &tmp.path().join("input"),
        json!([table("alpha")]),
        json!([]),
    );
    let out = tmp.path().join("site");
    let result = run(&[
        "generate",
        "--input",
        "fixtures/contract/model.json",
        "--schema-dir",
        root.to_str().unwrap(),
        "--error-catalog",
        "tests/fixtures/error-catalog/real/sc-composer.errors.json",
        "--html",
        out.to_str().unwrap(),
        "--theme",
        r##"{"accent":"#123456","bg":"#abcdef"}"##,
        "--json",
    ]);
    let data = envelope(&result);
    assert_eq!(data["ok"], true, "{data}");
    let cli = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(cli.contains("href=\"schema/index.html\""));
    assert!(cli.contains("href=\"errors/index.html\""));
    let schema = fs::read_to_string(out.join("schema/index.html")).unwrap();
    assert!(schema.contains("href=\"../errors/index.html\""));
    let error_index = fs::read_to_string(out.join("errors/index.html")).unwrap();
    assert!(error_index.contains("href=\"../schema/index.html\""));
    let entry = data["data"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["kind"] == "error-entry")
        .unwrap()["path"]
        .as_str()
        .unwrap();
    for file in [
        out.join("index.html"),
        out.join("schema/index.html"),
        PathBuf::from(entry),
    ] {
        let html = fs::read_to_string(file).unwrap();
        assert!(html.contains("--accent:#123456"));
        assert!(html.contains("--bg:#abcdef"));
        assert!(html.contains("<aside class=\"pane\">"));
        assert!(html.contains("<article class=\"pane\""));
    }
}
#[test]
fn warnings_are_actionable_and_do_not_fail_generation() {
    let tmp = tempfile::tempdir().unwrap();
    let mut t = table("missing");
    t.as_object_mut().unwrap().remove("comment");
    t.as_object_mut().unwrap().remove("def");
    t["columns"][0].as_object_mut().unwrap().remove("comment");
    t["constraints"] =
        json!([{"name":"-","type":"CHECK","table":"missing","columns":["id"],"def":""}]);
    t["indexes"] = json!([{"name":"i","table":"missing","columns":["id"],"def":""}]);
    t["triggers"] = json!([{"name":"tr","def":""}]);
    let root = snapshot(&tmp.path().join("in"), json!([t]), json!([]));
    let out = tmp.path().join("site");
    let args = [
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
    ];
    let mut json_args = args.to_vec();
    json_args.push("--json");
    let json_out = run(&json_args);
    assert!(json_out.status.success());
    let data = envelope(&json_out);
    let warnings = data["data"]["warnings"].as_array().unwrap();
    for code in [
        "DOCLI.SCHEMA.TABLE_COMMENT",
        "DOCLI.SCHEMA.COLUMN_COMMENT",
        "DOCLI.SCHEMA.UNNAMED_CONSTRAINT",
        "DOCLI.SCHEMA.DEFINITION",
        "DOCLI.SCHEMA.NO_HISTORY_LABELS",
    ] {
        assert!(
            warnings.iter().any(|w| w["code"] == code),
            "{code}: {warnings:?}"
        );
    }
    for (code, field) in [
        ("DOCLI.SCHEMA.TABLE_COMMENT", "comment"),
        ("DOCLI.SCHEMA.COLUMN_COMMENT", "columns.id.comment"),
        ("DOCLI.SCHEMA.UNNAMED_CONSTRAINT", "constraints[0].name"),
        ("DOCLI.SCHEMA.DEFINITION", "table.def"),
        ("DOCLI.SCHEMA.DEFINITION", "constraints[0].def"),
        ("DOCLI.SCHEMA.DEFINITION", "indexes.i.def"),
        ("DOCLI.SCHEMA.DEFINITION", "triggers.tr.def"),
    ] {
        assert!(
            warnings.iter().any(|w| w["code"] == code
                && w["snapshot"] == "demo/sqlite.tbls.json"
                && w["table"] == "missing"
                && w["field"] == field),
            "missing precise warning {code} {field}"
        );
    }
    for warning in warnings {
        assert!(!warning["snapshot"].as_str().unwrap().is_empty());
        assert!(!warning["field"].as_str().unwrap().is_empty());
        assert!(!warning["fix"].as_str().unwrap().is_empty());
    }
    let detail = fs::read_to_string(out.join("schema/demo/missing.html")).unwrap();
    let visible = detail.split("<script id=\"docli-data\"").next().unwrap();
    for note in [
        "No comment recorded for table missing",
        "No comment recorded for column id",
        "No DDL recorded for table missing",
        "No definition text recorded",
        "No definition recorded for index i",
        "No definition recorded for trigger tr",
    ] {
        assert!(visible.contains(note), "missing note: {note}");
    }
    let human = run(&args);
    assert!(human.status.success());
    let stderr = String::from_utf8(human.stderr).unwrap();
    assert!(stderr.contains("DOCLI.SCHEMA.COLUMN_COMMENT"));
    assert!(stderr.contains("demo/sqlite.tbls.json"));
    assert!(stderr.contains("Add a column COMMENT"));
}
#[test]
fn complete_labelled_snapshots_emit_no_false_warnings() {
    let tmp = tempfile::tempdir().unwrap();
    let mut complete = table("complete");
    complete["constraints"] = json!([{"name":"ck","type":"CHECK","table":"complete","columns":["id"],"def":"CHECK(id>0)"}]);
    complete["indexes"] =
        json!([{"name":"idx","table":"complete","columns":["id"],"def":"CREATE INDEX idx"}]);
    complete["triggers"] = json!([{"name":"tr","def":"CREATE TRIGGER tr"}]);
    let old = snapshot(
        &tmp.path().join("old"),
        json!([complete.clone()]),
        json!([]),
    );
    let new = snapshot(&tmp.path().join("new"), json!([complete]), json!([]));
    let out = tmp.path().join("site");
    let history = format!("v1={}", old.display());
    let output = run(&[
        "generate",
        "--schema-history",
        &history,
        "--schema-dir",
        new.to_str().unwrap(),
        "--schema-label",
        "v2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    let data = envelope(&output);
    assert_eq!(data["ok"], true, "{data}");
    assert_eq!(data["data"]["warnings"], json!([]));
}
#[test]
fn relationships_use_deterministic_depth_and_omit_unrelated_tables() {
    let tmp = tempfile::tempdir().unwrap();
    let input = snapshot(
        &tmp.path().join("in"),
        json!([
            table("a"),
            table("b"),
            table("c"),
            table("d"),
            table("orphan")
        ]),
        json!([
            relation("b", "a"),
            relation("c", "b"),
            relation("b", "c"),
            relation("d", "c")
        ]),
    );
    let mut pages = Vec::new();
    for n in ["one", "two"] {
        let out = tmp.path().join(n);
        let output = run(&[
            "generate",
            "--schema-dir",
            input.to_str().unwrap(),
            "--html",
            out.to_str().unwrap(),
            "--json",
        ]);
        assert!(output.status.success());
        pages.push(fs::read_to_string(out.join("schema/index.html")).unwrap());
    }
    assert_eq!(pages[0], pages[1]);
    let svg = pages[0]
        .split("<svg ")
        .nth(1)
        .unwrap()
        .split("</svg>")
        .next()
        .unwrap();
    assert_eq!(svg.matches("marker-end=").count(), 4);
    assert!(svg.contains("d=\"M 220 40 L 250 40\""));
    assert!(!svg.contains("orphan"));
    let x = |name: &str| -> usize {
        let after = svg
            .split(&format!("<a href=\"demo/{name}.html\"><rect x=\""))
            .nth(1)
            .unwrap();
        after.split('"').next().unwrap().parse().unwrap()
    };
    assert!(x("a") < x("b"));
    assert_eq!(x("b"), x("c"));
    assert!(x("c") < x("d"));
    let empty = snapshot(
        &tmp.path().join("empty"),
        json!([table("orphan")]),
        json!([]),
    );
    let out = tmp.path().join("empty-site");
    let response = run(&[
        "generate",
        "--schema-dir",
        empty.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert!(response.status.success());
    assert!(!fs::read_to_string(out.join("schema/index.html"))
        .unwrap()
        .contains("relationship-diagram\"><h2>"));
}
#[test]
fn removed_table_page_uses_its_last_snapshot_and_is_in_navigation() {
    let tmp = tempfile::tempdir().unwrap();
    let mut earliest_table = table("gone");
    earliest_table["columns"].as_array_mut().unwrap().push(
        json!({"name":"earlier_only","type":"text","nullable":true,"comment":"earlier state"}),
    );
    let earliest = snapshot(
        &tmp.path().join("earliest"),
        json!([earliest_table]),
        json!([]),
    );
    let mut old_table = table("gone");
    old_table["columns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"last_column","type":"text","nullable":true,"comment":"last state"}));
    let old = snapshot(&tmp.path().join("old"), json!([old_table]), json!([]));
    let mut postgres = table("gone");
    postgres["columns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"pg_only","type":"text","nullable":true,"comment":"postgres state"}));
    fs::write(
        old.join("demo/postgres.tbls.json"),
        serde_json::to_vec(&json!({"name":"demo","tables":[postgres],"relations":[]})).unwrap(),
    )
    .unwrap();
    let new = snapshot(
        &tmp.path().join("new"),
        json!([table("current")]),
        json!([]),
    );
    let out = tmp.path().join("site");
    let history = format!("v1={}", old.display());
    let earliest_history = format!("v0={}", earliest.display());
    let output = run(&[
        "generate",
        "--schema-history",
        &earliest_history,
        "--schema-history",
        &history,
        "--schema-dir",
        new.to_str().unwrap(),
        "--schema-label",
        "v2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    let data = envelope(&output);
    assert_eq!(data["ok"], true, "{data}");
    let schema_outputs: Vec<_> = data["data"]["outputs"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["kind"].as_str().unwrap_or("").starts_with("schema-"))
        .collect();
    let kinds = schema_outputs
        .iter()
        .map(|item| item["kind"].as_str().unwrap())
        .collect::<std::collections::BTreeSet<_>>();
    for expected in [
        "schema-index",
        "schema-table",
        "schema-removed-table",
        "schema-changes-index",
        "schema-changes",
    ] {
        assert!(
            kinds.contains(expected),
            "missing schema output kind {expected}: {kinds:?}"
        );
    }
    for item in schema_outputs {
        let path = item["path"].as_str().unwrap();
        let html = fs::read_to_string(path).unwrap();
        assert_eq!(html.matches("id=\"schema-search\"").count(), 1, "{path}");
    }
    let page = fs::read_to_string(out.join("schema/removed/demo/gone.html")).unwrap();
    assert!(page.contains("last present in v1"));
    assert!(page.contains("last_column"));
    assert!(page.contains("pg_only"));
    let sqlite_panel = page
        .split("<h3>sqlite</h3>")
        .nth(1)
        .unwrap()
        .split("</section>")
        .next()
        .unwrap();
    assert!(sqlite_panel.contains("last_column"));
    assert!(!sqlite_panel.contains("earlier_only"));
    assert_eq!(page.matches("role=\"tab\"").count(), 2);
    assert!(page.contains("aria-current=\"page\""));
    for path in [
        "schema/index.html",
        "schema/demo/current.html",
        "schema/changes/v2.html",
    ] {
        let html = fs::read_to_string(out.join(path)).unwrap();
        assert!(html.contains("Removed tables"));
        assert!(html.contains("removed/demo/gone.html"));
        assert!(html.contains("aria-current=\"page\""));
    }
}

#[test]
fn nondefault_pack_theme_is_shared_by_all_page_families() {
    let tmp = tempfile::tempdir().unwrap();
    let root = snapshot(&tmp.path().join("in"), json!([table("alpha")]), json!([]));
    for pack in [
        "cli-doc",
        "templates/html/quarto-docs",
        "templates/html/fancytree-nav",
    ] {
        let out = tmp.path().join(if pack == "cli-doc" {
            "cli-doc"
        } else if pack.ends_with("quarto-docs") {
            "quarto"
        } else {
            "fancytree"
        });
        let result = run(&[
            "generate",
            "--input",
            "fixtures/contract/model.json",
            "--schema-dir",
            root.to_str().unwrap(),
            "--error-catalog",
            "tests/fixtures/error-catalog/real/sc-composer.errors.json",
            "--template",
            pack,
            "--theme",
            r##"{"accent":"#ab1357","bg":"#cdefab"}"##,
            "--html",
            out.to_str().unwrap(),
            "--json",
        ]);
        let data = envelope(&result);
        assert_eq!(data["ok"], true, "{data}");
        let detail = data["data"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == "error-entry")
            .unwrap()["path"]
            .as_str()
            .unwrap();
        for path in [
            out.join("index.html"),
            out.join("schema/index.html"),
            PathBuf::from(detail),
        ] {
            let html = fs::read_to_string(path).unwrap();
            assert!(html.contains("#ab1357"));
            assert!(html.contains("#cdefab"));
            let pack_token = if pack == "cli-doc" {
                "--card:"
            } else {
                "--sidebar-bg:"
            };
            assert!(html.contains(pack_token), "{pack} missing {pack_token}");
        }
        let error_index_html = fs::read_to_string(out.join("errors/index.html")).unwrap();
        assert!(
            error_index_html.contains("@media print"),
            "selected pack's later styles must be retained"
        );
        if pack != "cli-doc" {
            for path in [out.join("schema/index.html"), out.join("errors/index.html")] {
                assert!(fs::read_to_string(path)
                    .unwrap()
                    .contains("--border:var(--sidebar-border)"));
            }
        }
    }
}
#[test]
fn table_sections_hide_sqlite_autoindexes_and_show_only_concrete_missing_notes() {
    let tmp = tempfile::tempdir().unwrap();
    let mut t = table("alpha");
    t["constraints"] = json!([{"name":"-","type":"CHECK","table":"alpha","columns":["id"],"def":"CHECK(id>0)"},{"name":"sqlite_autoindex_alpha_1","type":"PRIMARY KEY","table":"alpha","columns":["id"],"def":"PRIMARY KEY(id)"}]);
    t["indexes"] = json!([{"name":"sqlite_autoindex_alpha_1","table":"alpha","columns":["id"],"def":"PRIMARY KEY(id)"}]);
    let root = snapshot(
        &tmp.path().join("in"),
        json!([t, table("empty")]),
        json!([]),
    );
    let out = tmp.path().join("site");
    let response = run(&[
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert!(response.status.success());
    let html = fs::read_to_string(out.join("schema/demo/alpha.html")).unwrap();
    let visible = html.split("<script id=\"docli-data\"").next().unwrap();
    assert!(visible.contains("CHECK(id&gt;0)"));
    assert!(!visible.contains("sqlite_autoindex_alpha_1"));
    assert!(!visible.contains("<h3>Indexes</h3>"));
    assert!(!visible.contains("<h3>Triggers</h3>"));
    assert!(visible.contains("<details><summary>DDL</summary>"));
    assert!(visible.contains("<td>not null</td>"));
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    let index_body = index.split("<script id=\"docli-data\"").next().unwrap();
    let name_cell = index_body
        .split("<td><a href=\"demo/alpha.html\">")
        .nth(1)
        .unwrap()
        .split("</td>")
        .next()
        .unwrap();
    assert!(!name_cell.contains("table description"));
    assert!(visible.contains("table description"));
    assert!(!visible.contains("class=\"note\""));
}

#[test]
fn real_atm_core_snapshot_warnings_match_actual_missing_fields() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("site");
    let old = "fixtures/schema/atm-core/v1.7.0";
    let current = "fixtures/schema/atm-core/v1.7.2";
    let history = format!("v1.7.0={old}");
    let response = run(&[
        "generate",
        "--schema-history",
        &history,
        "--schema-dir",
        current,
        "--schema-label",
        "v1.7.2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    let data = envelope(&response);
    assert_eq!(data["ok"], true, "{data}");
    let warnings = data["data"]["warnings"].as_array().unwrap();
    assert!(!warnings
        .iter()
        .any(|w| w["code"] == "DOCLI.SCHEMA.NO_HISTORY_LABELS"));
    let raw: Value = serde_json::from_slice(
        &fs::read("fixtures/schema/atm-core/v1.7.2/mail/sqlite.tbls.json").unwrap(),
    )
    .unwrap();
    for table in raw["tables"].as_array().unwrap() {
        let name = table["name"].as_str().unwrap();
        let matching: Vec<_> = warnings
            .iter()
            .filter(|w| w["snapshot"] == "v1.7.2/mail/sqlite.tbls.json" && w["table"] == name)
            .collect();
        let present = |v: &Value| v.as_str().is_some_and(|s| !s.trim().is_empty());
        if present(&table["comment"]) {
            assert!(
                !matching
                    .iter()
                    .any(|w| w["code"] == "DOCLI.SCHEMA.TABLE_COMMENT"),
                "{name}"
            );
        }
        if present(&table["def"]) {
            assert!(
                !matching.iter().any(|w| w["field"] == "table.def"),
                "{name}"
            );
        }
        for column in table["columns"].as_array().unwrap() {
            if present(&column["comment"]) {
                let field = format!("columns.{}.comment", column["name"].as_str().unwrap());
                assert!(
                    !matching.iter().any(|w| w["field"] == field),
                    "{name}.{field}"
                );
            }
        }
        for (n, constraint) in table["constraints"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
        {
            if present(&constraint["def"]) {
                let field = format!("constraints[{n}].def");
                assert!(
                    !matching.iter().any(|w| w["field"] == field),
                    "{name}.{field}"
                );
            }
            if constraint["name"]
                .as_str()
                .is_some_and(|v| !v.trim().is_empty() && v != "-")
            {
                let field = format!("constraints[{n}].name");
                assert!(
                    !matching.iter().any(|w| w["field"] == field),
                    "{name}.{field}"
                );
            }
        }
        for (collection, prefix) in [("indexes", "indexes"), ("triggers", "triggers")] {
            for item in table[collection].as_array().into_iter().flatten() {
                if present(&item["def"]) {
                    let field = format!("{prefix}.{}.def", item["name"].as_str().unwrap());
                    assert!(
                        !matching.iter().any(|w| w["field"] == field),
                        "{name}.{field}"
                    );
                }
            }
        }
    }
}

#[test]
fn unique_tags_do_not_claim_individual_uniqueness_for_composite_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let mut t = table("alpha");
    t["columns"] = json!([{"name":"id","type":"int","nullable":false,"comment":"id"},{"name":"first","type":"text","nullable":false,"comment":"first"},{"name":"last","type":"text","nullable":false,"comment":"last"},{"name":"email","type":"text","nullable":false,"comment":"email"}]);
    t["constraints"] = json!([{"name":"pk","type":"PRIMARY KEY","table":"alpha","columns":["id"],"def":"PRIMARY KEY(id)"},{"name":"pair","type":"UNIQUE","table":"alpha","columns":["first","last"],"def":"UNIQUE(first,last)"}]);
    t["indexes"] = json!([{"name":"pair_idx","table":"alpha","columns":["first","last"],"def":"CREATE UNIQUE INDEX pair_idx"},{"name":"id_idx","table":"alpha","columns":["id"],"def":"CREATE UNIQUE INDEX id_idx"},{"name":"email_idx","table":"alpha","columns":["email"],"def":"CREATE UNIQUE INDEX email_idx"}]);
    let input = snapshot(&tmp.path().join("in"), json!([t]), json!([]));
    let out = tmp.path().join("site");
    let response = run(&[
        "generate",
        "--schema-dir",
        input.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert!(response.status.success());
    let html = fs::read_to_string(out.join("schema/demo/alpha.html")).unwrap();
    let columns = html
        .split("<h3>Columns</h3>")
        .nth(1)
        .unwrap()
        .split("</tbody>")
        .next()
        .unwrap();
    let row = |name: &str| {
        columns
            .split(&format!("<code>{name}</code>"))
            .nth(1)
            .unwrap()
            .split("</tr>")
            .next()
            .unwrap()
    };
    assert!(row("id").contains("<span class=\"key\">PK</span>"));
    assert!(!row("id").contains("<span class=\"key\">UQ</span>"));
    assert!(row("email").contains("<span class=\"key\">UQ</span>"));
    assert!(!row("first").contains("<span class=\"key\">UQ</span>"));
    assert!(!row("last").contains("<span class=\"key\">UQ</span>"));
}

#[test]
fn relationship_diagram_escapes_hostile_table_names() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("in/demo");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(
        "tests/fixtures/schema/hostile/sqlite.tbls.json",
        dir.join("sqlite.tbls.json"),
    )
    .unwrap();
    let out = tmp.path().join("site");
    let response = run(&[
        "generate",
        "--schema-dir",
        tmp.path().join("in").to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert!(response.status.success());
    let html = fs::read_to_string(out.join("schema/index.html")).unwrap();
    let svg = html
        .split("<svg ")
        .nth(1)
        .unwrap()
        .split("</svg>")
        .next()
        .unwrap();
    assert!(svg.contains("&lt;/script&gt;"));
    assert!(!svg.contains("<img onerror"));
    assert!(!svg.contains("</script"));
    assert!(svg.contains("marker-end="));
}

#[test]
fn warning_text_escapes_terminal_control_characters() {
    let tmp = tempfile::tempdir().unwrap();
    let mut t = table("hostile\u{1b}[31m");
    t.as_object_mut().unwrap().remove("comment");
    t["columns"][0]["name"] = json!("id\u{1b}[31m");
    t["columns"][0].as_object_mut().unwrap().remove("comment");
    let root = snapshot(&tmp.path().join("in"), json!([t]), json!([]));
    let out = tmp.path().join("site");
    let result = run(&[
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
    ]);
    assert!(result.status.success());
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(!stderr.contains('\u{1b}'));
    assert!(stderr.contains("\\u{1b}"));
}

#[test]
fn atm_history_warning_counts_cover_all_seven_snapshots() {
    let expected = [
        ("v1.2.0", 7, 46, 5),
        ("v1.2.2", 5, 39, 5),
        ("v1.4.2", 14, 116, 12),
        ("v1.5.0", 16, 129, 12),
        ("v1.6.0", 21, 177, 21),
        ("v1.7.0", 31, 256, 48),
        ("v1.7.2", 31, 256, 48),
    ];
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("site");
    let mut args = vec!["generate".to_owned()];
    for (version, ..) in &expected[..6] {
        args.extend([
            "--schema-history".to_owned(),
            format!("{version}=fixtures/schema/atm-core/{version}"),
        ]);
    }
    args.extend([
        "--schema-dir".into(),
        "fixtures/schema/atm-core/v1.7.2".into(),
        "--schema-label".into(),
        "v1.7.2".into(),
        "--html".into(),
        out.to_string_lossy().into_owned(),
        "--json".into(),
    ]);
    let output = run(&args.iter().map(String::as_str).collect::<Vec<_>>());
    let data = envelope(&output);
    assert_eq!(data["ok"], true, "{data}");
    let warnings = data["data"]["warnings"].as_array().unwrap();
    for (version, tables, columns, constraints) in expected {
        let snapshot = format!("{version}/mail/sqlite.tbls.json");
        for (code, count) in [
            ("TABLE_COMMENT", tables),
            ("COLUMN_COMMENT", columns),
            ("UNNAMED_CONSTRAINT", constraints),
            ("DEFINITION", 0),
        ] {
            let full = format!("DOCLI.SCHEMA.{code}");
            assert_eq!(
                warnings
                    .iter()
                    .filter(|w| w["snapshot"] == snapshot && w["code"] == full)
                    .count(),
                count,
                "{version} {code}"
            );
        }
    }
    assert_eq!(warnings.len(), 1295);
}

#[test]
fn human_warnings_are_bounded_and_json_remains_complete() {
    let tmp = tempfile::tempdir().unwrap();
    let mut items = Vec::new();
    for n in 0..10 {
        let mut t = table(&format!("t{n}"));
        t.as_object_mut().unwrap().remove("comment");
        items.push(t);
    }
    let root = snapshot(&tmp.path().join("in"), json!(items), json!([]));
    let out = tmp.path().join("site");
    let args = [
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
    ];
    let human = run(&args);
    assert!(human.status.success());
    let stderr = String::from_utf8(human.stderr).unwrap();
    let line = stderr
        .lines()
        .find(|line| line.contains("DOCLI.SCHEMA.TABLE_COMMENT"))
        .unwrap();
    assert!(line.contains("10 occurrence(s)"));
    assert!(line.contains("t0") && line.contains("t1") && line.contains("t2"));
    assert!(!line.contains("t3"));
    assert_eq!(
        stderr
            .lines()
            .filter(|line| line.contains("DOCLI.SCHEMA.TABLE_COMMENT"))
            .count(),
        1
    );
    let mut json_args = args.to_vec();
    json_args.push("--json");
    let json = envelope(&run(&json_args));
    assert_eq!(
        json["data"]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|w| w["code"] == "DOCLI.SCHEMA.TABLE_COMMENT")
            .count(),
        10
    );
}

#[test]
fn hidden_sqlite_autoindex_never_emits_definition_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let mut t = table("alpha");
    t["indexes"] =
        json!([{"name":"sqlite_autoindex_alpha_1", "table":"alpha", "columns":["id"], "def":""}]);
    t["constraints"] = json!([{"name":"sqlite_autoindex_alpha_1", "type":"PRIMARY KEY", "table":"alpha", "columns":["id"], "def":""}]);
    let root = snapshot(&tmp.path().join("in"), json!([t]), json!([]));
    let out = tmp.path().join("site");
    let response = run(&[
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    let data = envelope(&response);
    assert_eq!(data["ok"], true, "{data}");
    assert!(!data["data"]["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|w| w["field"] == "indexes.sqlite_autoindex_alpha_1.def"
            || w["field"] == "constraints[0].def"));
    assert!(!fs::read_to_string(out.join("schema/demo/alpha.html"))
        .unwrap()
        .split("<script id=\"docli-data\"")
        .next()
        .unwrap()
        .contains("sqlite_autoindex_alpha_1"));
}

#[test]
fn multi_database_diagram_has_one_heading_only_for_related_database() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("in");
    snapshot(
        &root,
        json!([table("parent"), table("child")]),
        json!([relation("child", "parent")]),
    );
    let other = root.join("other");
    fs::create_dir_all(&other).unwrap();
    fs::write(
        other.join("sqlite.tbls.json"),
        serde_json::to_vec(&json!({"name":"other", "tables":[table("isolated")], "relations":[]}))
            .unwrap(),
    )
    .unwrap();
    let out = tmp.path().join("site");
    let output = run(&[
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(envelope(&output)["ok"], true);
    let html = fs::read_to_string(out.join("schema/index.html")).unwrap();
    assert_eq!(html.matches("class=\"relationship-diagram\"").count(), 1);
    assert_eq!(html.matches("<h2>demo relationships</h2>").count(), 1);
    assert!(!html.contains("<h2>other relationships</h2>"));
    assert!(!html.contains("<h2>Relationships</h2>"));
}

#[test]
fn diagram_scales_and_bounds_long_table_names() {
    let tmp = tempfile::tempdir().unwrap();
    let long = "a_very_long_table_name_that_needs_sizing";
    let root = snapshot(
        &tmp.path().join("in"),
        json!([table(long), table("child")]),
        json!([relation("child", long)]),
    );
    let out = tmp.path().join("site");
    let output = run(&[
        "generate",
        "--schema-dir",
        root.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(envelope(&output)["ok"], true);
    let html = fs::read_to_string(out.join("schema/index.html")).unwrap();
    let svg = html
        .split("<svg ")
        .nth(1)
        .unwrap()
        .split("</svg>")
        .next()
        .unwrap();
    assert!(svg.contains("viewBox=\"0 0 "));
    assert!(svg.contains("style=\"width:100%;max-width:"));
    assert!(svg.contains("height:auto\""));
    assert!(svg.contains("textLength=\"180\" lengthAdjust=\"spacingAndGlyphs\""));
    assert!(svg.contains(long));
}

#[test]
fn composite_style_is_retained_for_error_catalog_with_nondefault_pack() {
    let tmp = tempfile::tempdir().unwrap();
    let root = snapshot(&tmp.path().join("in"), json!([table("alpha")]), json!([]));
    for with_cli in [false, true] {
        let out = tmp
            .path()
            .join(if with_cli { "cli" } else { "schema-only" });
        let mut args = vec![
            "generate",
            "--schema-dir",
            root.to_str().unwrap(),
            "--error-catalog",
            "tests/fixtures/error-catalog/real/sc-composer.errors.json",
            "--template",
            "templates/html/quarto-docs",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ];
        if with_cli {
            args.extend(["--input", "fixtures/contract/model.json"]);
        }
        let result = run(&args);
        let data = envelope(&result);
        assert_eq!(data["ok"], true, "{data}");
        let index = fs::read_to_string(out.join("errors/index.html")).unwrap();
        assert_eq!(index.matches("id=\"error-nav-search\"").count(), 0);
        assert_eq!(index.matches("id=\"error-search\"").count(), 1);
        let details: Vec<_> = data["data"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["kind"] == "error-entry")
            .collect();
        assert!(!details.is_empty());
        for detail in details {
            let path = detail["path"].as_str().unwrap();
            let html = fs::read_to_string(path).unwrap();
            assert_eq!(html.matches("id=\"error-search\"").count(), 0, "{path}");
            assert_eq!(html.matches("id=\"error-nav-search\"").count(), 1, "{path}");
            assert_eq!(
                html.matches("document.getElementById('error-nav-search').oninput")
                    .count(),
                1,
                "{path}"
            );
        }

        assert!(
            index.contains("--sidebar-bg:"),
            "selected template tokens must survive compaction"
        );
        assert!(
            index.contains("@media print"),
            "selected template trailing rules must survive compaction"
        );
        let detail = data["data"]["outputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["kind"] == "error-entry")
            .unwrap()["path"]
            .as_str()
            .unwrap();
        assert!(fs::read_to_string(detail)
            .unwrap()
            .contains("--sidebar-bg:"));
    }
}
