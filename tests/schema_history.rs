#![cfg(feature = "render")]
use serde_json::{json, Value};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn state(root: &Path, tables: Value) -> PathBuf {
    let dir = root.join("db");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("sqlite.tbls.json"),
        serde_json::to_vec(&json!({"name":"db","tables":tables})).unwrap(),
    )
    .unwrap();
    root.to_path_buf()
}
fn table(name: &str, ty: &str) -> Value {
    json!({"name":name,"type":"table","columns":[{"name":"id","type":ty,"nullable":false}]})
}
fn fixture(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let mut first_node = table("node", "int");
    first_node["columns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":"legacy", "type":"int", "nullable":true}));
    (
        state(
            &root.join("one"),
            json!([first_node, table("retired", "int"), table("gone", "int")]),
        ),
        state(&root.join("two"), json!([table("node", "text")])),
        state(
            &root.join("three"),
            json!([
                table("node", "blob"),
                table("retired", "int"),
                table("shared", "int")
            ]),
        ),
    )
}
fn command(args: &[&str]) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        !out.stdout.is_empty(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}
fn embedded(html: &str) -> Value {
    let marker = "<script id=\"docli-data\" type=\"application/json\">";
    let begin = html.find(marker).unwrap() + marker.len();
    let end = begin + html[begin..].find("</script>").unwrap();
    serde_json::from_str(&html[begin..end]).unwrap()
}
#[test]
fn three_versions_match_diff_reports_and_show_readdition() {
    let tmp = tempfile::tempdir().unwrap();
    let (one, two, three) = fixture(tmp.path());
    let out = tmp.path().join("out");
    let membership = tmp.path().join("membership.toml");
    fs::write(&membership, "shared = [\"shared\"]\n").unwrap();
    let history1 = format!("v1={}", one.display());
    let history2 = format!("v2={}", two.display());
    let result = command(&[
        "generate",
        "--schema-history",
        &history1,
        "--schema-history",
        &history2,
        "--schema-dir",
        three.to_str().unwrap(),
        "--schema-label",
        "v3",
        "--schema-membership",
        membership.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(result["ok"], true, "{result}");
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    assert!(index.contains("Removed tables"));
    assert!(index.contains("db.gone"));
    assert!(index.contains("removed in v2"));
    let data = embedded(&index);
    for (n, (old, new)) in [(&one, &two), (&two, &three)].iter().enumerate() {
        let report = command(&[
            "diff",
            "--kind",
            "schema",
            "--old",
            old.to_str().unwrap(),
            "--new",
            new.to_str().unwrap(),
            "--json",
        ]);
        let actual = &data["history"][n]["report"];
        assert_eq!(actual["changes"], report["data"]["changes"]);
        assert_eq!(actual["summary"], report["data"]["summary"]);
        let html = fs::read_to_string(out.join(format!("schema/changes/v{}.html", n + 2))).unwrap();
        assert!(html.contains("href=\"../db/node.html\""));
        let mut previous = 0;
        for (heading, field) in [
            ("Breaking", "breaking"),
            ("Needs review", "unknown"),
            ("Compatible", "compatible"),
        ] {
            let marker = format!("<section><h2>{heading}</h2>");
            let count = actual["summary"][field].as_u64().unwrap();
            if count == 0 {
                assert!(!html.contains(&marker));
                continue;
            }
            let offset = html.find(&marker).unwrap();
            assert!(offset >= previous);
            previous = offset;
            let section = html[offset..].split("</section>").next().unwrap();
            assert_eq!(section.matches("<li>").count() as u64, count);
        }
        for change in actual["changes"].as_array().unwrap() {
            assert!(html.contains(change["rule"].as_str().unwrap()));
        }
    }
    let changes_index = fs::read_to_string(out.join("schema/changes/index.html")).unwrap();
    assert!(changes_index.find(">v3</a>").unwrap() < changes_index.find(">v2</a>").unwrap());
    for entry in data["history"].as_array().unwrap() {
        let summary = &entry["report"]["summary"];
        let counts = format!(
            "<td>{}</td><td>{}</td><td>{}</td>",
            summary["breaking"], summary["unknown"], summary["compatible"]
        );
        assert!(changes_index.contains(&counts), "{counts}");
    }
    let retired = fs::read_to_string(out.join("schema/db/retired.html")).unwrap();
    assert!(retired.contains("removed in v2"));
    assert!(retired.contains("added in v3"));
    let node = fs::read_to_string(out.join("schema/db/node.html")).unwrap();
    assert!(node.contains("changed in v3"));
    let id_cell = node
        .split("<code>id</code>")
        .nth(1)
        .unwrap()
        .split("</td>")
        .next()
        .unwrap();
    assert!(id_cell.contains("changed in v3"));
    assert!(node.contains("Removed columns"));
    assert!(node.contains("legacy"));
    assert!(node.contains("removed in v2"));
    let removed_change = fs::read_to_string(out.join("schema/changes/v2.html")).unwrap();
    assert!(!removed_change.contains("../db/gone.html"));
    assert!(out.join("schema/changes/v2.html").exists());
    assert!(out.join("schema/changes/v3.html").exists());
}
#[test]
fn invalid_labels_and_slug_collisions_fail_before_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let (one, _, three) = fixture(tmp.path());
    let out = tmp.path().join("out");
    for name in [
        "../x",
        "a/b",
        ".hidden",
        "a.",
        "a..b",
        "index",
        "Index",
        "changes",
        "Changes",
        "con",
        &"a".repeat(65),
        "v3",
        "v-3",
    ] {
        let arg = format!("{name}={}", one.display());
        let label = if name == "v-3" { "v.3" } else { "v3" };
        let result = command(&[
            "generate",
            "--schema-history",
            &arg,
            "--schema-dir",
            three.to_str().unwrap(),
            "--schema-label",
            label,
            "--html",
            out.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(result["error"]["code"], "DOCLI.USAGE", "{name}: {result}");
        assert!(!out.exists());
    }
    let a = format!("V1={}", one.display());
    let b = format!("v1={}", one.display());
    let result = command(&[
        "generate",
        "--schema-history",
        &a,
        "--schema-history",
        &b,
        "--schema-dir",
        three.to_str().unwrap(),
        "--schema-label",
        "v3",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(result["error"]["code"], "DOCLI.USAGE");
    assert!(!out.exists());
}

fn files(root: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    fn walk(base: &Path, dir: &Path, result: &mut std::collections::BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                walk(base, &p, result);
            } else {
                result.insert(
                    p.strip_prefix(base).unwrap().to_owned(),
                    fs::read(&p).unwrap(),
                );
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(root, root, &mut out);
    out
}
#[test]
fn history_bytes_are_deterministic_across_absolute_roots() {
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    let mut outputs = Vec::new();
    for temp in [&a, &b] {
        let (one, two, three) = fixture(temp.path());
        let out = temp.path().join("out");
        let h1 = format!("v1={}", one.display());
        let h2 = format!("v2={}", two.display());
        for _ in 0..2 {
            let response = command(&[
                "generate",
                "--schema-history",
                &h1,
                "--schema-history",
                &h2,
                "--schema-dir",
                three.to_str().unwrap(),
                "--schema-label",
                "v3",
                "--html",
                out.to_str().unwrap(),
                "--json",
            ]);
            assert_eq!(response["ok"], true, "{response}");
            let generated = files(&out);
            for bytes in generated.values() {
                assert!(!String::from_utf8_lossy(bytes).contains(temp.path().to_str().unwrap()));
            }
            outputs.push(generated);
        }
    }
    assert!(outputs.windows(2).all(|pair| pair[0] == pair[1]));
}
#[test]
fn history_escapes_hostile_values_in_changes_and_tombstones() {
    let temp = tempfile::tempdir().unwrap();
    let hostile = "</script><script>window.__x=1</script><img onerror=alert(1)>&\"\u{2028}";
    let mut before = table("node", "int");
    before["columns"]
        .as_array_mut()
        .unwrap()
        .push(json!({"name":hostile,"type":"int","nullable":true}));
    before["comment"] = hostile.into();
    let mut after = table("node", "int");
    after["comment"] = format!("changed {hostile}").into();
    let old = state(
        &temp.path().join("old"),
        json!([before, table(hostile, "int")]),
    );
    let new = state(&temp.path().join("new"), json!([after]));
    let out = temp.path().join("out");
    let h = format!("v1={}", old.display());
    let result = command(&[
        "generate",
        "--schema-history",
        &h,
        "--schema-dir",
        new.to_str().unwrap(),
        "--schema-label",
        "v2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(result["ok"], true, "{result}");
    for (path, bytes) in files(&out) {
        let html = String::from_utf8(bytes).unwrap();
        assert_eq!(html.matches("</script").count(), 2, "{}", path.display());
        assert!(!html.contains(hostile));
        assert!(!html.contains("<img onerror"));
    }
    let changes = fs::read_to_string(out.join("schema/changes/v2.html")).unwrap();
    assert!(changes.contains("&lt;/script&gt;"));
    assert!(changes.contains("<code>&lt;/script&gt;&lt;script&gt;window.__x=1"));
    assert!(changes.contains(" → <code>changed &lt;/script&gt;"));
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    assert!(index.contains("Removed tables") && index.contains("&lt;/script&gt;"));
    let node = fs::read_to_string(out.join("schema/db/node.html")).unwrap();
    assert!(node.contains("Removed columns") && node.contains("&lt;/script&gt;"));
}
#[test]
fn real_atm_core_history_reports_match_every_pair() {
    let temp = tempfile::tempdir().unwrap();
    let out = temp.path().join("out");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/schema/atm-core");
    let tags = [
        "v1.2.0", "v1.2.2", "v1.4.2", "v1.5.0", "v1.6.0", "v1.7.0", "v1.7.2",
    ];
    let mut args: Vec<String> = vec!["generate".into()];
    for tag in &tags[..6] {
        args.extend([
            "--schema-history".into(),
            format!("{}={}", tag, root.join(tag).display()),
        ]);
    }
    args.extend([
        "--schema-dir".into(),
        root.join(tags[6]).display().to_string(),
        "--schema-label".into(),
        tags[6].into(),
        "--html".into(),
        out.display().to_string(),
        "--json".into(),
    ]);
    let result = command(&args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(result["ok"], true, "{result}");
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    let data = embedded(&index);
    assert_eq!(data["history"].as_array().unwrap().len(), 6);
    let changes_index = fs::read_to_string(out.join("schema/changes/index.html")).unwrap();
    // Fixed pins were derived from the f.5 atm-core snapshots and independently
    // audited against each release. Only the v1.2.2 -> v1.4.2 pin moved for
    // the widened team_roster CHECK (one add/remove pair became one unknown).
    let expected_summaries = [
        [2, 0, 0, 2],
        [2, 1, 27, 30],
        [0, 0, 4, 4],
        [0, 0, 6, 6],
        [0, 0, 11, 11],
        [0, 0, 0, 0],
    ];
    for (i, pair) in tags.windows(2).enumerate() {
        let old = root.join(pair[0]);
        let new = root.join(pair[1]);
        let diff = command(&[
            "diff",
            "--kind",
            "schema",
            "--old",
            old.to_str().unwrap(),
            "--new",
            new.to_str().unwrap(),
            "--json",
        ]);
        let report = &data["history"][i]["report"];
        assert_eq!(report["summary"], diff["data"]["summary"]);
        assert_eq!(report["changes"], diff["data"]["changes"]);
        let summary = &report["summary"];
        assert_eq!(
            [
                summary["breaking"].as_u64().unwrap(),
                summary["unknown"].as_u64().unwrap(),
                summary["compatible"].as_u64().unwrap(),
                report["changes"].as_array().unwrap().len() as u64,
            ],
            expected_summaries[i],
            "pinned summary for {} -> {}",
            pair[0],
            pair[1]
        );
        let label = pair[1].replace('.', "-");
        let page = fs::read_to_string(out.join(format!("schema/changes/{label}.html"))).unwrap();
        for (heading, field) in [
            ("Breaking", "breaking"),
            ("Needs review", "unknown"),
            ("Compatible", "compatible"),
        ] {
            let marker = format!("<section><h2>{heading}</h2>");
            let count = summary[field].as_u64().unwrap();
            if count == 0 {
                assert!(!page.contains(&marker));
            } else {
                let section = page
                    .split(&marker)
                    .nth(1)
                    .unwrap()
                    .split("</section>")
                    .next()
                    .unwrap();
                assert_eq!(section.matches("<li>").count() as u64, count);
            }
        }
        for change in report["changes"].as_array().unwrap() {
            assert!(page.contains(change["rule"].as_str().unwrap()));
        }
        assert!(changes_index.contains(&format!("{label}.html")));
    }
}

#[test]
fn removed_qualified_table_does_not_link_to_an_unrelated_current_table() {
    let temp = tempfile::tempdir().unwrap();
    let old = state(
        &temp.path().join("old"),
        json!([table("public.foo", "int"), table("other.foo", "int")]),
    );
    let new = state(&temp.path().join("new"), json!([table("foo", "int")]));
    let out = temp.path().join("out");
    let h = format!("v1={}", old.display());
    let response = command(&[
        "generate",
        "--schema-history",
        &h,
        "--schema-dir",
        new.to_str().unwrap(),
        "--schema-label",
        "v2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(response["ok"], true, "{response}");
    let html = fs::read_to_string(out.join("schema/changes/v2.html")).unwrap();
    for (name, file) in [("public.foo", "public-foo"), ("other.foo", "other-foo")] {
        let group = format!("<h3><a href=\"../removed/db/{file}.html\">db.{name}</a></h3>");
        assert!(html.contains(&group), "{group}");
        let section = html
            .split(&group)
            .nth(1)
            .unwrap()
            .split("</ul>")
            .next()
            .unwrap();
        assert!(section.contains("SCHEMA.TABLE.REMOVED"));
        assert!(!section.contains("../db/foo.html"));
    }
}

#[test]
fn table_removed_from_one_engine_keeps_its_removal_badge() {
    let temp = tempfile::tempdir().unwrap();
    let old = state(&temp.path().join("old"), json!([table("node", "int")]));
    let new = state(&temp.path().join("new"), json!([table("node", "int")]));
    fs::write(
        old.join("db/postgres.tbls.json"),
        serde_json::to_vec(&json!({"tables":[table("node","int")]})).unwrap(),
    )
    .unwrap();
    fs::write(
        new.join("db/postgres.tbls.json"),
        serde_json::to_vec(&json!({"tables":[]})).unwrap(),
    )
    .unwrap();
    let out = temp.path().join("out");
    let h = format!("v1={}", old.display());
    let response = command(&[
        "generate",
        "--schema-history",
        &h,
        "--schema-dir",
        new.to_str().unwrap(),
        "--schema-label",
        "v2",
        "--html",
        out.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(response["ok"], true, "{response}");
    let html = fs::read_to_string(out.join("schema/db/node.html")).unwrap();
    assert!(html.contains("removed in v2"));
    assert!(html.contains("not present in postgres"));
}

#[test]
fn incomplete_or_malformed_history_options_are_usage_errors() {
    let temp = tempfile::tempdir().unwrap();
    let (one, _, three) = fixture(temp.path());
    let out = temp.path().join("out");
    let history = format!("v1={}", one.display());
    let cases: Vec<Vec<&str>> = vec![
        vec![
            "generate",
            "--schema-history",
            "broken",
            "--schema-dir",
            three.to_str().unwrap(),
            "--schema-label",
            "v2",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-history",
            &history,
            "--schema-dir",
            three.to_str().unwrap(),
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-dir",
            three.to_str().unwrap(),
            "--schema-label",
            "v2",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-history",
            "v1=",
            "--schema-dir",
            three.to_str().unwrap(),
            "--schema-label",
            "v2",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-history",
            &history,
            "--schema-label",
            "v2",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
    ];
    for args in cases {
        let response = command(&args);
        assert_eq!(response["error"]["code"], "DOCLI.USAGE", "{response}");
        assert!(!out.exists());
    }
}

fn lifecycle_state(root: &Path, version: usize) -> PathBuf {
    fn col(name: &str, kind: &str) -> Value {
        json!({"name":name,"type":kind,"nullable":true})
    }
    fn with_columns(name: &str, columns: Vec<Value>) -> Value {
        json!({"name":name,"type":"table","columns":columns})
    }
    fn write_engine(root: &Path, db: &str, engine: &str, tables: Vec<Value>) {
        let dir = root.join(db);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{engine}.tbls.json")),
            serde_json::to_vec(&json!({"name":db,"tables":tables})).unwrap(),
        )
        .unwrap();
    }
    let mut columns = vec![col("id", "int")];
    if version == 1 {
        columns.extend([col("legacy", "int"), col("only_a", "int")]);
    }
    if version >= 3 {
        columns.push(col(
            "legacy",
            match version {
                3 => "int",
                4 => "text",
                _ => "blob",
            },
        ));
    }
    let mut sqlite = vec![
        with_columns("node", columns),
        table("other", "int"),
        table("multi", "int"),
    ];
    if version != 2 {
        let mut cyc_columns = vec![col("id", "int")];
        if version >= 4 {
            cyc_columns.push(col("new_one", "int"));
        }
        if version >= 5 {
            cyc_columns.push(col("new_two", "int"));
        }
        sqlite.push(with_columns("cyc", cyc_columns));
    }
    if version == 2 {
        sqlite.push(table("cyc2", "int"));
    }
    let mut postgres = vec![table("node", "int"), table("other", "int")];
    if matches!(version, 2 | 4 | 5) {
        postgres.push(table("multi", "int"));
    }
    let mut mysql = vec![table("node", "int"), table("other", "int")];
    if version >= 4 {
        mysql.push(table("multi", "int"));
    }
    write_engine(root, "alpha", "sqlite", sqlite);
    write_engine(root, "alpha", "postgres", postgres);
    write_engine(root, "alpha", "mysql", mysql);
    write_engine(root, "beta", "sqlite", vec![table("node", "int")]);
    root.to_owned()
}
fn badge_texts(html: &str) -> Vec<String> {
    html.split("<span class=\"schema-badge\">")
        .skip(1)
        .map(|part| {
            part.split_once('>')
                .unwrap()
                .1
                .split_once("</a>")
                .unwrap()
                .0
                .to_owned()
        })
        .collect()
}
fn table_badges(html: &str, name: &str) -> Vec<String> {
    let prefix = format!("<h2>{name}</h2>");
    badge_texts(
        html.split(&prefix)
            .nth(1)
            .unwrap()
            .split("<div data-tabs>")
            .next()
            .unwrap(),
    )
}
fn engine_panel<'a>(html: &'a str, engine: &str) -> &'a str {
    html.split(&format!("<h3>{engine}</h3>"))
        .nth(1)
        .unwrap()
        .split("</section>")
        .next()
        .unwrap()
}
fn tombstone_section(panel: &str) -> Option<&str> {
    panel
        .split("<h3>Removed columns</h3><ul>")
        .nth(1)
        .map(|s| s.split("</ul>").next().unwrap())
}
#[test]
fn lifecycle_badges_and_removed_column_tombstones_are_scoped() {
    let temp = tempfile::tempdir().unwrap();
    let versions: Vec<_> = (1..=5)
        .map(|n| lifecycle_state(&temp.path().join(format!("state{n}")), n))
        .collect();
    let mut args: Vec<String> = vec!["generate".into()];
    for (i, root) in versions[..4].iter().enumerate() {
        args.extend([
            "--schema-history".into(),
            format!("v{}={}", i + 1, root.display()),
        ]);
    }
    let out = temp.path().join("out");
    args.extend([
        "--schema-dir".into(),
        versions[4].display().to_string(),
        "--schema-label".into(),
        "v5".into(),
        "--html".into(),
        out.display().to_string(),
        "--json".into(),
    ]);
    let response = command(&args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(response["ok"], true, "{response}");
    let node = fs::read_to_string(out.join("schema/alpha/node.html")).unwrap();
    assert_eq!(table_badges(&node, "node"), ["changed in v5"]);
    let sqlite = engine_panel(&node, "sqlite");
    let legacy = sqlite
        .split("<code>legacy</code>")
        .nth(1)
        .unwrap()
        .split("</td>")
        .next()
        .unwrap();
    assert_eq!(
        badge_texts(legacy),
        ["removed in v2", "added in v3", "changed in v5"]
    );
    let tombstones = tombstone_section(sqlite).unwrap();
    assert!(tombstones.contains("only_a"));
    assert!(!tombstones.contains("legacy"));
    assert_eq!(badge_texts(tombstones), ["removed in v2"]);
    let only_a = tombstones
        .split("<li>only_a")
        .nth(1)
        .unwrap()
        .split("</li>")
        .next()
        .unwrap();
    assert_eq!(badge_texts(only_a), ["removed in v2"]);
    assert!(tombstone_section(engine_panel(&node, "postgres")).is_none());
    let other = fs::read_to_string(out.join("schema/alpha/other.html")).unwrap();
    assert!(tombstone_section(engine_panel(&other, "sqlite")).is_none());
    let beta = fs::read_to_string(out.join("schema/beta/node.html")).unwrap();
    assert!(tombstone_section(engine_panel(&beta, "sqlite")).is_none());
    let cyc = fs::read_to_string(out.join("schema/alpha/cyc.html")).unwrap();
    assert_eq!(
        table_badges(&cyc, "cyc"),
        ["removed in v2", "added in v3", "changed in v5"]
    );
    let cyc_sqlite = engine_panel(&cyc, "sqlite");
    let added_column = cyc_sqlite
        .split("<code>new_one</code>")
        .nth(1)
        .unwrap()
        .split("</td>")
        .next()
        .unwrap();
    assert_eq!(badge_texts(added_column), ["added in v4"]);
    let multi = fs::read_to_string(out.join("schema/alpha/multi.html")).unwrap();
    assert_eq!(
        table_badges(&multi, "multi"),
        ["added in v2", "removed in v3", "added in v4"]
    );
    let index = fs::read_to_string(out.join("schema/index.html")).unwrap();
    assert!(index.contains("<a href=\"changes/index.html\">Schema changes</a>"));
    let removed = index
        .split("<article class=\"pane\">")
        .nth(1)
        .unwrap()
        .split("<h2>Removed tables</h2>")
        .nth(1)
        .unwrap()
        .split("</section>")
        .next()
        .unwrap();
    assert!(removed.contains("alpha.cyc2"));
    assert!(!removed.contains("alpha.cyc "));
    assert_eq!(badge_texts(removed), ["added in v2", "removed in v3"]);
}

#[test]
fn history_requires_directory_even_with_explicit_schema_files() {
    let temp = tempfile::tempdir().unwrap();
    let (old, _, new) = fixture(temp.path());
    let out = temp.path().join("out");
    let history = format!("v1={}", old.display());
    let schema = format!("db/sqlite={}", new.join("db/sqlite.tbls.json").display());
    let cases = vec![
        vec![
            "generate",
            "--schema-history",
            &history,
            "--schema-label",
            "v2",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-history",
            &history,
            "--schema-label",
            "v2",
            "--schema",
            &schema,
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
        vec![
            "generate",
            "--schema-history",
            &history,
            "--schema-label",
            "v2",
            "--schema",
            &schema,
            "--schema-dir",
            new.to_str().unwrap(),
            "--html",
            out.to_str().unwrap(),
            "--json",
        ],
    ];
    for args in cases {
        let response = command(&args);
        assert_eq!(response["error"]["code"], "DOCLI.USAGE", "{response}");
        assert_eq!(
            response["error"]["details"]["cause"],
            "--schema-history requires --schema-dir as the newest state",
            "{response}"
        );
        assert!(!out.exists());
    }
}
