#![cfg(feature = "render")]

use std::fs;
use std::process::Command as ProcessCommand;

use clap::{Arg, Command};
use docli::{from_clap, CliModel};
use serde_json::{json, Value};

fn read_repo_file(path: &str) -> String {
    fs::read_to_string(format!("{}/{}", env!("CARGO_MANIFEST_DIR"), path))
        .unwrap_or_else(|error| panic!("read {path}: {error}"))
}

fn assert_empty_sections(value: &Value) {
    assert_eq!(value["sections"]["environment"], json!([]));
    assert_eq!(value["sections"]["exit_codes"], json!([]));
    assert_eq!(value["sections"]["error_codes"], json!([]));
    assert_eq!(value["see_also"], json!([]));
    assert_eq!(value["error_catalog"], json!([]));
    if let Some(subcommands) = value["subcommands"].as_array() {
        for subcommand in subcommands {
            assert_empty_sections(subcommand);
        }
    }
}

fn embedded_model(html: &str) -> Value {
    let opening = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(opening).expect("docli-data script") + opening.len();
    let end = html[start..]
        .find("</script>")
        .map(|offset| start + offset)
        .expect("docli-data closing tag");
    serde_json::from_str(&html[start..end]).expect("embedded model JSON")
}

fn strip_embedded_json(html: &str) -> String {
    let mut result = html.to_owned();
    for id in ["docli-data", "docli-search"] {
        let opening = format!("<script id=\"{id}\" type=\"application/json\">");
        let start = result.find(&opening).expect("embedded JSON script") + opening.len();
        let end = result[start..]
            .find("</script>")
            .map(|offset| start + offset)
            .expect("embedded JSON closing tag");
        result.replace_range(start..end, "");
    }
    result
}

fn assert_invalid_model_json(input_json: &str, expected_path: &[&str], expected_kind: &str) {
    assert_invalid_model_json_key(input_json, expected_path, expected_kind, "sections");
}

fn assert_invalid_model_json_key(
    input_json: &str,
    expected_path: &[&str],
    expected_kind: &str,
    key: &str,
) {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = dir.path().join("model.json");
    let output_dir = dir.path().join("generated");
    fs::write(&input, input_json).expect("write input model");
    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_docli"))
        .args([
            "generate",
            "--input",
            input.to_str().expect("input path"),
            "--html",
            output_dir.to_str().expect("output path"),
            "--json",
        ])
        .output()
        .expect("run docli generate");

    assert_eq!(output.status.code(), Some(2));
    let envelope: Value = serde_json::from_slice(&output.stdout).expect("error envelope");
    assert_eq!(envelope["error"]["code"], "DOCLI.INPUT_INVALID");
    assert_eq!(
        envelope["error"]["details"]["command_path"],
        json!(expected_path)
    );
    assert_eq!(envelope["error"]["details"]["kind"], expected_kind);
    assert!(envelope["error"]["details"]["message"]
        .as_str()
        .expect("issue message")
        .contains(key));
    assert!(
        !output_dir.exists(),
        "invalid model created output directory {}",
        output_dir.display()
    );
}

fn assert_reserved_href_rejected(input_json: &str, expected_path: &[&str]) {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = dir.path().join("model.json");
    let output_dir = dir.path().join("generated");
    fs::write(&input, input_json).expect("write input model");
    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_docli"))
        .args([
            "generate",
            "--input",
            input.to_str().expect("input path"),
            "--html",
            output_dir.to_str().expect("output path"),
            "--json",
        ])
        .output()
        .expect("run docli generate");
    assert_eq!(output.status.code(), Some(2));
    let envelope: Value = serde_json::from_slice(&output.stdout).expect("error envelope");
    assert_eq!(envelope["error"]["code"], "DOCLI.INPUT_INVALID");
    assert_eq!(
        envelope["error"]["details"]["command_path"],
        json!(expected_path)
    );
    assert_eq!(envelope["error"]["details"]["kind"], "invalid_shape");
    let message = envelope["error"]["details"]["message"]
        .as_str()
        .expect("issue message");
    assert!(message.contains("see_also"), "{message}");
    assert!(message.contains("resolved_href"), "{message}");
    assert!(!output_dir.exists(), "reserved field created output");
}

fn assert_valid_model_json(input_json: &str) {
    let dir = tempfile::tempdir().expect("tempdir");
    let input = dir.path().join("model.json");
    let output_dir = dir.path().join("generated");
    fs::write(&input, input_json).expect("write input model");
    let output = ProcessCommand::new(env!("CARGO_BIN_EXE_docli"))
        .args([
            "generate",
            "--input",
            input.to_str().expect("input path"),
            "--html",
            output_dir.to_str().expect("output path"),
            "--json",
        ])
        .output()
        .expect("run docli generate");
    assert_eq!(output.status.code(), Some(0));
    let envelope: Value = serde_json::from_slice(&output.stdout).expect("success envelope");
    assert_eq!(envelope["ok"], true);
    assert!(output_dir.join("index.html").is_file());
}

#[test]
fn pre_phase_e_model_loads_and_renders_unchanged() {
    let legacy_json = read_repo_file("fixtures/compat/pre-phase-e.model.json");
    assert_eq!(legacy_json, read_repo_file("fixtures/contract/model.json"));
    let model: CliModel = serde_json::from_str(&legacy_json).expect("legacy model");
    assert_eq!(model.sections, Default::default());
    model
        .validate()
        .expect("legacy model has no invalid sections");

    let rendered_html = docli::render::html::render(&model);
    let contract_html = read_repo_file("fixtures/contract/index.html");
    assert_eq!(
        strip_embedded_json(&rendered_html),
        strip_embedded_json(&contract_html)
    );
    assert_eq!(
        docli::render::markdown::render(&model),
        read_repo_file("fixtures/contract/manual.md")
    );
}

#[test]
fn pre_phase_e_reserved_key_conflict_is_invalid() {
    let no_reserved_keys = read_repo_file("fixtures/compat/pre-phase-e.model.json");
    let legacy: CliModel = serde_json::from_str(&no_reserved_keys).expect("legacy model");
    legacy.validate().expect("no reserved keys remains valid");
    assert_valid_model_json(&no_reserved_keys);

    assert_invalid_model_json(
        &read_repo_file("fixtures/compat/pre-phase-e-sections-wrong-shape.model.json"),
        &["compat"],
        "invalid_shape",
    );
    assert_invalid_model_json(
        &read_repo_file("fixtures/compat/pre-phase-e-sections-nested-conflict.model.json"),
        &["compat", "run"],
        "invalid_shape",
    );
    assert_invalid_model_json(
        r#"{"name":"compat","sections":null}"#,
        &["compat"],
        "invalid_shape",
    );
    assert_invalid_model_json_key(
        &read_repo_file("fixtures/compat/pre-phase-e-see-also-wrong-shape.model.json"),
        &["compat"],
        "invalid_shape",
        "see_also",
    );
    assert_invalid_model_json_key(
        &read_repo_file("fixtures/compat/pre-phase-e-see-also-nested-wrong-shape.model.json"),
        &["compat", "run"],
        "invalid_shape",
        "see_also",
    );
    assert_invalid_model_json(
        &read_repo_file("fixtures/compat/pre-phase-e-sections-semantic-invalid.model.json"),
        &["compat"],
        "empty_field",
    );
    assert_invalid_model_json(
        r#"{"name":"compat","subcommands":[{"name":"run","sections":{"environment":[{"name":"A"},{"name":"A"}]}}]}"#,
        &["compat", "run"],
        "duplicate_name",
    );

    assert_reserved_href_rejected(
        &read_repo_file("fixtures/compat/pre-phase-e-see-also-resolved-href.model.json"),
        &["compat"],
    );
    assert_reserved_href_rejected(
        r##"{"name":"compat","subcommands":[{"name":"run","see_also":[{"href":"https://example.test","resolved_href":"#run"}]}]}"##,
        &["compat", "run"],
    );
}

#[test]
fn see_also_semantic_invalid_names_key() {
    for (json, path) in [
        (
            r#"{"name":"compat","see_also":[{"href":"javascript:alert(1)"}]}"#,
            ["compat"].as_slice(),
        ),
        (
            r#"{"name":"compat","subcommands":[{"name":"run","see_also":[{}]}]}"#,
            ["compat", "run"].as_slice(),
        ),
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("model.json");
        let output_dir = dir.path().join("generated");
        fs::write(&input, json).expect("write invalid link");
        let output = ProcessCommand::new(env!("CARGO_BIN_EXE_docli"))
            .args([
                "generate",
                "--input",
                input.to_str().unwrap(),
                "--html",
                output_dir.to_str().unwrap(),
                "--json",
            ])
            .output()
            .expect("run docli generate");
        assert_eq!(output.status.code(), Some(2));
        let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(envelope["error"]["code"], "DOCLI.INPUT_INVALID");
        assert_eq!(envelope["error"]["details"]["command_path"], json!(path));
        assert_eq!(envelope["error"]["details"]["kind"], "invalid_link");
        assert!(envelope["error"]["details"]["message"]
            .as_str()
            .unwrap()
            .contains("see_also"));
        assert!(!output_dir.exists());
    }
}

#[test]
fn reserved_shape_without_command_path_uses_existing_serde_cause() {
    for json in [
        r#"{"sections":null}"#,
        r#"{"name":"compat","subcommands":[{"sections":null}]}"#,
    ] {
        let dir = tempfile::tempdir().expect("tempdir");
        let input = dir.path().join("model.json");
        let output_dir = dir.path().join("generated");
        fs::write(&input, json).expect("write input model");
        let output = ProcessCommand::new(env!("CARGO_BIN_EXE_docli"))
            .args([
                "generate",
                "--input",
                input.to_str().expect("input path"),
                "--html",
                output_dir.to_str().expect("output path"),
                "--json",
            ])
            .output()
            .expect("run docli generate");

        assert_eq!(output.status.code(), Some(2));
        let envelope: Value = serde_json::from_slice(&output.stdout).expect("error envelope");
        assert_eq!(envelope["error"]["code"], "DOCLI.INPUT_INVALID");
        assert!(envelope["error"]["details"]["cause"].is_string());
        assert!(envelope["error"]["details"].get("kind").is_none());
        assert!(envelope["error"]["details"].get("command_path").is_none());
        assert!(!output_dir.exists());
    }
}

#[test]
fn sections_semantic_invalid_names_key() {
    assert_invalid_model_json(
        &read_repo_file("fixtures/compat/pre-phase-e-sections-semantic-invalid.model.json"),
        &["compat"],
        "empty_field",
    );
}

#[test]
fn phase_e_fields_default_and_serialize() {
    let model: CliModel = serde_json::from_str(r#"{"name":"old"}"#).expect("old model");
    assert_eq!(model.sections, Default::default());
    assert!(model.see_also.is_empty());

    let encoded = serde_json::to_value(&model).expect("serialize model");
    assert_eq!(encoded["sections"]["environment"], json!([]));
    assert_eq!(encoded["sections"]["exit_codes"], json!([]));
    assert_eq!(encoded["sections"]["error_codes"], json!([]));
    assert_eq!(encoded["see_also"], json!([]));
    assert_eq!(encoded["error_catalog"], json!([]));
}

#[test]
fn nullable_section_options_are_serialized_as_null() {
    let source = json!({
        "name": "demo",
        "sections": {
            "environment": [{"name": "DEMO_CONFIG"}],
            "error_codes": [{"code": "DEMO.INVALID", "meaning": "invalid"}]
        }
    });
    let model: CliModel = serde_json::from_value(source).expect("deserialize partial items");
    let serialized = serde_json::to_value(&model).expect("serialize partial items");
    let environment = &serialized["sections"]["environment"][0];
    let error_code = &serialized["sections"]["error_codes"][0];

    assert!(environment.as_object().unwrap().contains_key("option"));
    assert!(environment["option"].is_null());
    assert!(error_code.as_object().unwrap().contains_key("exit_code"));
    assert!(error_code["exit_code"].is_null());
}

#[test]
fn sections_unknown_keys_round_trip() {
    let source = json!({
        "name": "demo",
        "sections": {
            "vendor_sections": {"nested": true},
            "environment": [{
                "name": "DEMO_CONFIG", "vendor_environment": [1, 2]
            }],
            "exit_codes": [{
                "code": 7, "meaning": "partial", "vendor_exit": "kept"
            }],
            "error_codes": [{
                "code": "DEMO.INVALID", "meaning": "invalid", "exit_code": 2,
                "vendor_error": {"kept": true}
            }]
        }
    });
    let model: CliModel = serde_json::from_value(source.clone()).expect("deserialize model");
    let round_trip = serde_json::to_value(&model).expect("serialize model");

    assert_eq!(
        round_trip["sections"]["vendor_sections"],
        source["sections"]["vendor_sections"]
    );
    let serialized_sections = &round_trip["sections"];
    assert_eq!(
        serialized_sections["environment"][0]["vendor_environment"],
        source["sections"]["environment"][0]["vendor_environment"]
    );
    assert_eq!(
        serialized_sections["exit_codes"][0]["vendor_exit"],
        source["sections"]["exit_codes"][0]["vendor_exit"]
    );
    assert_eq!(
        serialized_sections["error_codes"][0]["vendor_error"],
        source["sections"]["error_codes"][0]["vendor_error"]
    );
    assert_eq!(
        serialized_sections["error_codes"][0],
        json!({
            "code": "DEMO.INVALID",
            "meaning": "invalid",
            "exit_code": 2,
            "vendor_error": {"kept": true}
        })
    );
    assert_eq!(round_trip["error_catalog"], json!([]));
    assert_eq!(model.sections.extra["vendor_sections"]["nested"], true);
    assert_eq!(
        model.sections.environment[0].extra["vendor_environment"],
        json!([1, 2])
    );
    assert_eq!(model.sections.exit_codes[0].extra["vendor_exit"], "kept");
    assert_eq!(
        model.sections.error_codes[0].extra["vendor_error"]["kept"],
        true
    );
}

#[test]
fn see_also_unknown_keys_round_trip() {
    let source = json!({
        "name": "demo",
        "see_also": [{
            "cli": "demo",
            "command": ["run"],
            "label": "Run",
            "vendor_link": {"kept": true}
        }]
    });
    let model: CliModel = serde_json::from_value(source.clone()).expect("deserialize see_also");
    let encoded = serde_json::to_value(&model).expect("serialize model");
    assert_eq!(
        encoded["see_also"][0],
        json!({
            "cli": "demo",
            "command": ["run"],
            "href": null,
            "label": "Run",
            "vendor_link": {"kept": true}
        })
    );
    for key in ["cli", "command", "href", "label", "vendor_link"] {
        assert!(encoded["see_also"][0].get(key).is_some(), "missing {key}");
    }
    assert_eq!(model.see_also[0].extra["vendor_link"]["kept"], true);
}

#[test]
fn sections_empty_keys_emit() {
    let minimal: CliModel =
        serde_json::from_str(&read_repo_file("tests/fixtures/minimal-model.json"))
            .expect("minimal model");
    let minimal_json: Value = serde_json::from_str(
        &docli::contract::serialize_docli_model(minimal.clone()).expect("serialize minimal"),
    )
    .expect("minimal JSON");
    assert_empty_sections(&minimal_json);

    let clap_model =
        from_clap(&Command::new("demo").arg(Arg::new("config").long("config").env("DEMO_CONFIG")));
    let clap_json: Value = serde_json::from_str(
        &docli::contract::serialize_docli_model(clap_model).expect("serialize clap model"),
    )
    .expect("from_clap JSON");
    assert_eq!(
        clap_json["sections"]["environment"][0]["name"],
        "DEMO_CONFIG"
    );
    assert_eq!(clap_json["sections"]["exit_codes"], json!([]));
    assert_eq!(clap_json["sections"]["error_codes"], json!([]));
    assert_eq!(clap_json["see_also"], json!([]));

    let fixture: CliModel = serde_json::from_str(&read_repo_file("fixtures/contract/model.json"))
        .expect("contract model");
    let serialized_fixture = docli::contract::serialize_docli_model(fixture)
        .expect("serialize explicit empty fixture model");
    let fixture: CliModel = serde_json::from_str(&serialized_fixture).expect("parse fixture JSON");
    let html = docli::render::html::render(&fixture);
    assert_empty_sections(&embedded_model(&html));
    assert_eq!(embedded_model(&html)["see_also"], json!([]));
}

#[test]
fn dump_cli_model_lists_every_contract_code_and_exit_code() {
    let dump = std::process::Command::new(env!("CARGO_BIN_EXE_dump-cli-model"))
        .output()
        .expect("run dump-cli-model");
    assert!(
        dump.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&dump.stderr)
    );
    let model: Value = serde_json::from_slice(&dump.stdout).expect("dump JSON");
    let error_codes = model["sections"]["error_codes"]
        .as_array()
        .expect("error codes");
    assert_eq!(error_codes.len(), docli::contract::ErrorCode::ALL.len());
    for (actual, expected) in error_codes.iter().zip(docli::contract::ErrorCode::ALL) {
        assert_eq!(actual["code"], expected.as_str());
        assert_eq!(actual["meaning"], expected.meaning());
        assert_eq!(actual["exit_code"], expected.exit_code());
        assert_eq!(
            expected.kind(),
            match expected.exit_code() {
                docli::contract::EXIT_VALIDATION => docli::contract::ErrorKind::Validation,
                docli::contract::EXIT_NOT_FOUND => docli::contract::ErrorKind::NotFound,
                docli::contract::EXIT_DEPENDENCY => docli::contract::ErrorKind::Dependency,
                docli::contract::EXIT_INTERNAL => docli::contract::ErrorKind::Internal,
                other => panic!("unexpected contract exit code {other}"),
            }
        );
    }
    let exit_codes = model["sections"]["exit_codes"]
        .as_array()
        .expect("exit codes");
    assert_eq!(exit_codes.len(), docli::contract::EXIT_CODES.len());
    for (actual, (code, meaning)) in exit_codes.iter().zip(docli::contract::EXIT_CODES) {
        assert_eq!(actual["code"], *code);
        assert_eq!(actual["meaning"], *meaning);
    }
}
