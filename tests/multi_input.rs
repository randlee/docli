#![cfg(feature = "render")]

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
    assert!(data["index"].is_null());
    assert!(!out.join("index.html").exists());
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
    assert_eq!(bytes, first);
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
    for args in [
        vec!["--input", "-", "--input", "-"],
        vec!["--input", a_s, "--input", b_s, "--markdown", "manual.md"],
        vec!["--input", "-", "--dotnet-project", "host.csproj"],
    ] {
        let mut all = vec!["generate"];
        all.extend(args);
        all.extend(["--html", out_s, "--json"]);
        let result = run(&all);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.USAGE");
        assert!(!out.exists());
    }
    let result = generate(GenerateRequest {
        inputs: vec![
            InputSource::File(a),
            InputSource::DotnetProject("host.csproj".into()),
        ],
        html_dir: Some(out.clone()),
        preview: false,
        template: None,
        theme: None,
        markdown: None,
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
    assert!(!dir.join("index.html").exists());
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
