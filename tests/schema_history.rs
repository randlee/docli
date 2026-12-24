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
    (
        state(
            &root.join("one"),
            json!([table("node", "int"), table("retired", "int")]),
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
        for change in actual["changes"].as_array().unwrap() {
            assert!(html.contains(change["rule"].as_str().unwrap()));
        }
    }
    let changes_index = fs::read_to_string(out.join("schema/changes/index.html")).unwrap();
    assert!(changes_index.find(">v3</a>").unwrap() < changes_index.find(">v2</a>").unwrap());
    let retired = fs::read_to_string(out.join("schema/db/retired.html")).unwrap();
    assert!(retired.contains("removed in v2"));
    assert!(retired.contains("added in v3"));
    let node = fs::read_to_string(out.join("schema/db/node.html")).unwrap();
    assert!(node.contains("changed in v3"));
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
