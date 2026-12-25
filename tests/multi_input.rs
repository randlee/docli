#![cfg(feature = "render")]
#[path = "common/identifier_layout.rs"]
mod identifier_layout;
#[path = "common/strict_json.rs"]
mod strict_json;

use docli::ops::{generate, GenerateRequest, InputSource};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn model(path: &Path, name: &str) {
    let mut value: Value =
        serde_json::from_str(include_str!("../fixtures/contract/model.json")).unwrap();
    value["name"] = json!(name);
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}
fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(args)
        .output()
        .unwrap()
}
fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn multi_pages_have_ordered_real_artifacts_and_single_envelope_is_unchanged() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("first.json");
    let b = temp.path().join("second.json");
    model(&a, "First CLI");
    model(&b, "Second CLI");
    let out = temp.path().join("out");
    let args = [
        "generate",
        "--input",
        a.to_str().unwrap(),
        "--input",
        b.to_str().unwrap(),
        "--html",
        out.to_str().unwrap(),
        "--json",
    ];
    let result = run(&args);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let envelope: Value = serde_json::from_slice(&result.stdout).unwrap();
    let data = &envelope["data"];
    assert_eq!(data["input"], a.to_str().unwrap());
    assert_eq!(data["model_name"], "First CLI");
    assert_eq!(data["html_dir"], out.to_str().unwrap());
    assert_eq!(
        data["index"]["path"],
        out.join("index.html").to_str().unwrap()
    );
    assert!(out.join("index.html").exists());
    for (i, (name, file)) in [
        ("First CLI", "first-cli.html"),
        ("Second CLI", "second-cli.html"),
    ]
    .iter()
    .enumerate()
    {
        let path = out.join(file);
        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            data["pages"][i],
            json!({"name": name, "path": path, "bytes": bytes.len(), "sha256": hash(&bytes)})
        );
        assert_eq!(
            data["outputs"][i],
            json!({"kind": "html", "path": path, "bytes": bytes.len(), "sha256": hash(&bytes)})
        );
    }
    let first = fs::read(out.join("first-cli.html")).unwrap();
    assert!(run(&args).status.success());
    assert_eq!(first, fs::read(out.join("first-cli.html")).unwrap());
    let single = temp.path().join("single");
    let result = run(&[
        "generate",
        "--input",
        a.to_str().unwrap(),
        "--html",
        single.to_str().unwrap(),
        "--json",
    ]);
    assert!(result.status.success());
    let bytes = fs::read(single.join("index.html")).unwrap();
    strict_json::assert_legacy_page(
        &identifier_layout::without_identifier_layout(
            std::str::from_utf8(&bytes).unwrap(),
            true,
            false,
        ),
        include_str!("../fixtures/join-single/first-cli.html"),
    );
    let expected = json!({"version":"1", "ok":true, "data":{"operation":"generate", "input":a, "model_name":"First CLI", "html_dir":single, "preview_dir":null, "outputs":[{"kind":"html", "path":single.join("index.html"), "bytes":bytes.len(), "sha256":hash(&bytes)}]}, "error":null});
    let actual: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(actual, expected);
}

#[test]
fn conflicts_report_inputs_and_never_write() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    let b = temp.path().join("b.json");
    let out = temp.path().join("out");
    let a_s = a.to_str().unwrap();
    let b_s = b.to_str().unwrap();
    let out_s = out.to_str().unwrap();
    for (first, second, reason) in [
        ("Same", "Same", "Duplicate root"),
        ("Same CLI", "same-cli", "Duplicate page"),
        ("!!!", "Other", "Empty page"),
    ] {
        model(&a, first);
        model(&b, second);
        let args = ["generate", "--input", a_s, "--input", b_s, "--html", out_s];
        let human = run(&args);
        assert_eq!(human.status.code(), Some(2));
        let text = String::from_utf8(human.stderr).unwrap();
        assert!(text.contains(reason) && text.contains(a_s));
        let mut json_args = args.to_vec();
        json_args.push("--json");
        let result = run(&json_args);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.USAGE");
        let cause = value["error"]["details"]["cause"].as_str().unwrap();
        assert!(cause.contains(reason) && cause.contains(a_s));
        if reason != "Empty page" {
            assert!(cause.contains(b_s) && text.contains(b_s));
        }
        assert!(!out.exists());
    }
    let result = generate({
        let mut request = GenerateRequest::new(vec![
            InputSource::File(a),
            InputSource::DotnetProject("host.csproj".into()),
        ]);
        request.strict_links = false;
        request.html_file = None;
        request.up_href = None;
        request.up_label = None;
        request.no_up_link = false;
        request.index_name = None;
        request.index_title = None;
        request.no_index = false;
        request.cross_links = false;
        request.error_catalogs = Vec::new();
        request.error_overlays = Vec::new();
        request.error_catalog_dir = None;
        request.schema_dir = None;
        request.schema_files = Vec::new();
        request.schema_membership = None;
        request.schema_history = Vec::new();
        request.schema_label = None;
        request.html_dir = Some(out.clone());
        request.preview = false;
        request.template = None;
        request.theme = None;
        request.markdown = None;
        request
    });
    assert_eq!(
        serde_json::to_value(result.error.unwrap().code).unwrap(),
        "DOCLI.USAGE"
    );
    assert!(!out.exists());
}

#[test]
fn preview_uses_same_page_names() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    let b = temp.path().join("b.json");
    model(&a, "Alpha");
    model(&b, "Beta");
    let result = run(&[
        "generate",
        "--input",
        a.to_str().unwrap(),
        "--input",
        b.to_str().unwrap(),
        "--preview",
        "--json",
    ]);
    assert!(result.status.success());
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    let dir = Path::new(value["data"]["preview_dir"].as_str().unwrap());
    assert!(dir.join("alpha.html").exists() && dir.join("beta.html").exists());
    assert!(dir.join("index.html").exists());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn stdin_can_be_one_input_and_invalid_second_model_writes_nothing() {
    use std::io::Write;
    use std::process::Stdio;
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    model(&a, "Alpha");
    let out = temp.path().join("out");
    let mut child = Command::new(env!("CARGO_BIN_EXE_docli"))
        .args([
            "generate",
            "--input",
            a.to_str().unwrap(),
            "--input",
            "-",
            "--html",
            out.to_str().unwrap(),
            "--json",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut value: Value =
        serde_json::from_str(include_str!("../fixtures/contract/model.json")).unwrap();
    value["name"] = json!("stdin tool");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(serde_json::to_string(&value).unwrap().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(out.join("alpha.html").exists() && out.join("stdin-tool.html").exists());
    let bad = temp.path().join("bad.json");
    fs::write(&bad, "not json").unwrap();
    let other = temp.path().join("other");
    let output = run(&[
        "generate",
        "--input",
        a.to_str().unwrap(),
        "--input",
        bad.to_str().unwrap(),
        "--html",
        other.to_str().unwrap(),
        "--json",
    ]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.INPUT_INVALID");
    assert!(!other.exists());
    model(&bad, "index");
    let output = run(&[
        "generate",
        "--input",
        a.to_str().unwrap(),
        "--input",
        bad.to_str().unwrap(),
        "--html",
        other.to_str().unwrap(),
        "--json",
    ]);
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.USAGE");
    assert!(value["error"]["details"]["cause"]
        .as_str()
        .unwrap()
        .contains("index.html"));
    assert!(!other.exists());
}

#[test]
fn specific_conflicts_identify_inputs_in_json_and_human_output() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("alpha.json");
    let b = temp.path().join("beta.json");
    model(&a, "Alpha");
    model(&b, "Beta");
    let out = temp.path().join("out");
    let a_s = a.to_str().unwrap();
    let b_s = b.to_str().unwrap();
    let out_s = out.to_str().unwrap();
    for (args, reason, offenders) in [
        (
            vec!["--input", "-", "--input", "-"],
            "stdin may occur only once",
            vec!["- (stdin)", "- (stdin)"],
        ),
        (
            vec!["--input", a_s, "--input", b_s, "--markdown", "manual.md"],
            "--markdown cannot be used with multiple inputs",
            vec![a_s, b_s],
        ),
        (
            vec!["--input", "-", "--dotnet-project", "host.csproj"],
            "--dotnet-project cannot be combined with --input",
            vec!["- (stdin)", "host.csproj"],
        ),
    ] {
        let mut all = vec!["generate"];
        all.extend(args);
        all.extend(["--html", out_s]);
        assert_conflict(temp.path(), &all, reason, &offenders);
        assert!(!out.exists());
        assert!(!temp.path().join("manual.md").exists());
    }
    model(&b, "index");
    let args = ["generate", "--input", a_s, "--input", b_s, "--html", out_s];
    assert_conflict(
        temp.path(),
        &args,
        "Page name 'index.html' is reserved for the index",
        &[b_s],
    );
    assert!(!out.exists());
}

fn assert_conflict(cwd: &Path, args: &[&str], reason: &str, offenders: &[&str]) {
    let human = Command::new(env!("CARGO_BIN_EXE_docli"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(human.status.code(), Some(2));
    let stderr = String::from_utf8(human.stderr).unwrap();
    let json = Command::new(env!("CARGO_BIN_EXE_docli"))
        .current_dir(cwd)
        .args(args)
        .arg("--json")
        .output()
        .unwrap();
    assert_eq!(json.status.code(), Some(2));
    let value: Value = serde_json::from_slice(&json.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.USAGE");
    let cause = value["error"]["details"]["cause"].as_str().unwrap();
    for text in [&stderr[..], cause] {
        assert!(text.contains(reason), "missing reason in {text}");
        for offender in offenders {
            let expected = offenders.iter().filter(|other| *other == offender).count();
            assert!(
                text.matches(offender).count() >= expected,
                "missing {offender} in {text}"
            );
        }
    }
    assert_ne!(
        value["error"]["suggested_action"],
        value["error"]["message"]
    );
}

#[test]
fn single_input_accepts_names_reserved_or_empty_in_multi_input() {
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("model.json");
    for (i, name) in ["index", "!!!"].iter().enumerate() {
        model(&input, name);
        let out = temp.path().join(format!("out-{i}"));
        let result = run(&[
            "generate",
            "--input",
            input.to_str().unwrap(),
            "--html",
            out.to_str().unwrap(),
            "--json",
        ]);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["data"]["model_name"], *name);
        assert!(out.join("index.html").exists());
        assert!(value["data"].get("pages").is_none());
        assert!(value["data"].get("index").is_none());
    }
}

#[test]
fn multi_input_invalid_second_input_writes_nothing() {
    let temp = tempfile::tempdir().unwrap();
    let first = temp.path().join("first.json");
    let second = temp.path().join("second.json");
    let out = temp.path().join("out");
    model(&first, "valid");
    for (invalid, kind) in [
        (
            serde_json::json!({"name":"invalid","sections":{"environment":[{"name":"DUP"},{"name":"DUP"}]}}),
            "duplicate_name",
        ),
        (
            serde_json::json!({"name":"invalid","sections":"bad shape"}),
            "invalid_shape",
        ),
    ] {
        fs::write(&second, serde_json::to_vec(&invalid).unwrap()).unwrap();
        let result = run(&[
            "generate",
            "--input",
            first.to_str().unwrap(),
            "--input",
            second.to_str().unwrap(),
            "--html",
            out.to_str().unwrap(),
            "--json",
        ]);
        assert_eq!(result.status.code(), Some(2));
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.INPUT_INVALID");
        assert_eq!(value["error"]["details"]["kind"], kind);
        assert_eq!(
            value["error"]["details"]["command_path"],
            serde_json::json!(["invalid"])
        );
        assert!(!out.exists());
    }
}
