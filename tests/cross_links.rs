#![cfg(feature = "render")]
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(args)
        .output()
        .unwrap()
}
fn p(path: &Path) -> &str {
    path.to_str().unwrap()
}
fn json_out(out: &std::process::Output) -> Value {
    serde_json::from_slice(&out.stdout).unwrap()
}
fn save(path: &Path, value: Value) {
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}
fn embedded(path: &Path) -> Value {
    let html = fs::read_to_string(path).unwrap();
    let marker = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

#[test]
fn cross_cli_targets_are_exact_and_use_shared_collision_anchors() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    save(
        &a,
        json!({"name":"Alpha","see_also":[{"cli":"Beta Tool","command":["run-once"]},{"cli":"Beta Tool"},{"cli":"Alpha"},{"command":["export"]}],"subcommands":[{"name":"export"}]}),
    );
    save(
        &b,
        json!({"name":"Beta Tool","subcommands":[{"name":"Run Once"},{"name":"run-once"}]}),
    );
    let result = run(&[
        "generate",
        "--input",
        p(&a),
        "--input",
        p(&b),
        "--html",
        p(&out),
        "--json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    let value = json_out(&result);
    assert!(value["data"].get("unresolved_links").is_none());
    assert!(result.stderr.is_empty());
    let model = embedded(&out.join("alpha.html"));
    let links = &model["see_also"];
    assert_eq!(
        links[0]["resolved_href"],
        "beta-tool.html#beta-tool-run-once-2"
    );
    assert_eq!(links[1]["resolved_href"], "beta-tool.html#beta-tool");
    assert_eq!(links[2]["resolved_href"], "#alpha");
    assert_eq!(links[3]["resolved_href"], "#alpha-export");
    let target = fs::read_to_string(out.join("beta-tool.html")).unwrap();
    assert!(target.contains("id=\"beta-tool-run-once-2\""));
}

#[test]
fn unresolved_success_and_strict_failure_have_matching_reports() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    save(
        &a,
        json!({"name":"Alpha","subcommands":[{"name":"export","see_also":[{"cli":"beta","command":["import"]},{"cli":"Beta","command":["missing"]}]}]}),
    );
    save(&b, json!({"name":"Beta","subcommands":[{"name":"import"}]}));
    let args = [
        "generate",
        "--input",
        p(&a),
        "--input",
        p(&b),
        "--html",
        p(&out),
    ];
    let mut json_args = args.to_vec();
    json_args.push("--json");
    let nonstrict = run(&json_args);
    assert!(nonstrict.status.success());
    let value = json_out(&nonstrict);
    let expected = json!([{"from":"Alpha export","cli":"beta","command":["import"]},{"from":"Alpha export","cli":"Beta","command":["missing"]}]);
    assert_eq!(value["data"]["unresolved_links"], expected);
    assert!(nonstrict.stderr.is_empty());
    let projected = embedded(&out.join("alpha.html"));
    assert!(projected["subcommands"][0]["see_also"][0]["resolved_href"].is_null());
    fs::remove_dir_all(&out).unwrap();
    let human = run(&args);
    assert!(human.status.success());
    let diagnostics = String::from_utf8(human.stderr).unwrap();
    assert_eq!(
        diagnostics
            .lines()
            .filter(|line| line.starts_with("unresolved link:"))
            .count(),
        2
    );
    fs::remove_dir_all(&out).unwrap();
    let mut strict_args = args.to_vec();
    strict_args.push("--strict-links");
    let strict_human = run(&strict_args);
    assert_eq!(strict_human.status.code(), Some(2));
    let strict_text = String::from_utf8(strict_human.stderr).unwrap();
    let strict_lines: Vec<_> = strict_text
        .lines()
        .filter(|line| line.starts_with("unresolved link:"))
        .collect();
    assert_eq!(strict_lines, diagnostics.lines().collect::<Vec<_>>());
    assert!(!out.exists());
    strict_args.push("--json");
    let strict = run(&strict_args);
    let value = json_out(&strict);
    assert_eq!(value["error"]["code"], "DOCLI.INPUT_INVALID");
    assert_eq!(
        value["error"]["details"],
        json!({"unresolved_links":expected})
    );
    assert!(strict.stderr.is_empty());
    assert!(!out.exists());
}

#[test]
fn single_input_omits_new_fields_when_resolved_and_reports_unresolved() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("a.json");
    let out = tmp.path().join("out");
    save(&input, json!({"name":"alpha","see_also":[{"cli":"alpha"}]}));
    let args = [
        "generate",
        "--input",
        p(&input),
        "--html",
        p(&out),
        "--json",
    ];
    let result = run(&args);
    assert!(result.status.success());
    let value = json_out(&result);
    assert!(value["data"].get("pages").is_none());
    assert!(value["data"].get("index").is_none());
    assert!(value["data"].get("unresolved_links").is_none());
    assert!(result.stderr.is_empty());
    let mut strict_resolved = args.to_vec();
    strict_resolved.push("--strict-links");
    let strict_success = run(&strict_resolved);
    assert!(strict_success.status.success());
    assert_eq!(strict_success.stdout, result.stdout);
    assert!(strict_success.stderr.is_empty());
    let human = run(&args[..args.len() - 1]);
    assert!(human.status.success());
    assert!(human.stderr.is_empty());
    save(
        &input,
        json!({"name":"alpha","see_also":[{"command":["absent"]}]}),
    );
    let result = run(&args);
    assert!(result.status.success());
    let value = json_out(&result);
    assert_eq!(
        value["data"]["unresolved_links"],
        json!([{"from":"alpha","cli":null,"command":["absent"]}])
    );
    assert!(value["data"].get("pages").is_none());
    assert!(value["data"].get("index").is_none());
    let human = run(&args[..args.len() - 1]);
    assert!(human.status.success());
    assert!(String::from_utf8(human.stderr)
        .unwrap()
        .contains("unresolved link: alpha -> (current) absent"));
    fs::remove_dir_all(&out).unwrap();
    let mut strict = args.to_vec();
    strict.push("--strict-links");
    let result = run(&strict);
    assert_eq!(json_out(&result)["error"]["code"], "DOCLI.INPUT_INVALID");
    assert!(!out.exists());
}

#[test]
fn duplicate_root_names_remain_usage_before_output() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a");
    let b = tmp.path().join("b");
    let out = tmp.path().join("out");
    save(&a, json!({"name":"alpha"}));
    save(&b, json!({"name":"alpha"}));
    let result = run(&[
        "generate",
        "--input",
        p(&a),
        "--input",
        p(&b),
        "--html",
        p(&out),
        "--strict-links",
        "--json",
    ]);
    assert_eq!(json_out(&result)["error"]["code"], "DOCLI.USAGE");
    assert!(!out.exists());
}

#[test]
fn second_input_unresolved_and_explicit_href_in_strict_mode() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    save(&a, json!({"name":"alpha"}));
    save(
        &b,
        json!({"name":"beta","subcommands":[{"name":"run","see_also":[{"cli":"missing","command":["target"]}]}]}),
    );
    let args = [
        "generate",
        "--input",
        p(&a),
        "--input",
        p(&b),
        "--html",
        p(&out),
        "--json",
    ];
    let normal = run(&args);
    assert!(normal.status.success());
    let expected = json!([{"from":"beta run","cli":"missing","command":["target"]}]);
    assert_eq!(json_out(&normal)["data"]["unresolved_links"], expected);
    fs::remove_dir_all(&out).unwrap();
    let mut strict = args.to_vec();
    strict.push("--strict-links");
    let failure = run(&strict);
    assert_eq!(failure.status.code(), Some(2));
    assert_eq!(
        json_out(&failure)["error"]["details"]["unresolved_links"],
        expected
    );
    assert!(!out.exists());
    save(
        &b,
        json!({"name":"beta","see_also":[{"href":"https://example.test/guide"},{"cli":"alpha"}]}),
    );
    let success = run(&strict);
    assert!(
        success.status.success(),
        "{}",
        String::from_utf8_lossy(&success.stdout)
    );
    assert!(json_out(&success)["data"].get("unresolved_links").is_none());
    let projected = embedded(&out.join("beta.html"));
    assert_eq!(
        projected["see_also"][0]["resolved_href"],
        "https://example.test/guide"
    );
}

#[test]
fn root_target_human_diagnostic_has_no_trailing_space() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("a.json");
    let out = tmp.path().join("out");
    save(&input, json!({"name":"alpha","see_also":[{"cli":"beta"}]}));
    let args = ["generate", "--input", p(&input), "--html", p(&out)];
    let result = run(&args);
    assert!(result.status.success());
    assert_eq!(
        String::from_utf8(result.stderr).unwrap(),
        "unresolved link: alpha -> beta\n"
    );
    fs::remove_dir_all(&out).unwrap();
    let mut strict = args.to_vec();
    strict.push("--strict-links");
    let result = run(&strict);
    assert_eq!(result.status.code(), Some(2));
    assert_eq!(
        String::from_utf8(result.stderr)
            .unwrap()
            .lines()
            .next()
            .unwrap(),
        "unresolved link: alpha -> beta"
    );
    assert!(!out.exists());
}
