#![cfg(feature = "render")]

//! Integration tests for every `DOCLI.*` error code (`REQ-DOCLI-CLI-003`, `REQ-DOCLI-CLI-008`).
//!
//! Agents and automation must receive one actionable version `"1"` envelope on `--json`.

mod common;

use std::fs;

use common::envelope::{
    assert_failure, assert_human_actionable, assert_json_mode_stdout_only_envelope, assert_success,
    parse_envelope,
};
use common::harness::{docli_bin, run, unique_dir, write_demo_model};

fn assert_exit(output: &std::process::Output, code: i32) {
    assert_eq!(
        output.status.code(),
        Some(code),
        "stderr={}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn docli_usage_unknown_command_json() {
    let output = run(&mut docli_bin(), &["not-a-command", "--json"]);
    assert_exit(&output, 2);
    let envelope = parse_envelope(&output.stdout);
    let error = assert_failure(
        output.status.code(),
        &envelope,
        2,
        "validation",
        "DOCLI.USAGE",
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("not-a-command"));
    assert_eq!(error["details"]["cause"], action);
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_usage_invalid_flag_json() {
    let output = run(&mut docli_bin(), &["generate", "--not-a-flag", "--json"]);
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.USAGE",
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("--not-a-flag"));
    assert_eq!(error["details"]["cause"], action);
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_usage_show_without_paths_json() {
    let output = run(&mut docli_bin(), &["show", "--json"]);
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.USAGE",
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("--html"));
    assert!(action.contains("--markdown"));
    assert_eq!(error["details"]["cause"], action);
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_usage_show_without_paths_human() {
    let output = run(&mut docli_bin(), &["show"]);
    assert_exit(&output, 2);
    assert_human_actionable(&output.stderr, "DOCLI.USAGE", &["--html", "--markdown"]);
}

#[test]
fn docli_input_not_found_json() {
    let dir = unique_dir();
    let missing = dir.join("missing.json");
    let output = run(
        &mut docli_bin(),
        &["generate", "--input", missing.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 3);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        3,
        "not_found",
        "DOCLI.INPUT_NOT_FOUND",
    );
    assert_eq!(error["details"]["path"], missing.to_string_lossy().as_ref());
    assert!(error["suggested_action"]
        .as_str()
        .unwrap()
        .contains(missing.to_string_lossy().as_ref()));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_not_found_human() {
    let dir = unique_dir();
    let missing = dir.join("missing.json");
    let output = run(
        &mut docli_bin(),
        &["generate", "--input", missing.to_str().unwrap()],
    );
    assert_exit(&output, 3);
    assert_human_actionable(
        &output.stderr,
        "DOCLI.INPUT_NOT_FOUND",
        &[missing.to_string_lossy().as_ref()],
    );
}

#[test]
fn docli_input_invalid_parse_error_json() {
    let dir = unique_dir();
    let bad = dir.join("bad.json");
    fs::write(&bad, "{\"name\": 1}").unwrap();
    let output = run(
        &mut docli_bin(),
        &["generate", "--input", bad.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    let cause = error["details"]["cause"].as_str().expect("serde cause");
    assert!(!cause.is_empty());
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains(bad.to_string_lossy().as_ref()));
    assert!(action.contains(cause));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_empty_file_json() {
    let dir = unique_dir();
    let empty = dir.join("empty.json");
    fs::write(&empty, "").unwrap();
    let output = run(
        &mut docli_bin(),
        &["generate", "--input", empty.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(error["details"], serde_json::json!({}));
    assert!(error["message"].as_str().unwrap().contains("model JSON"));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_human() {
    let dir = unique_dir();
    let bad = dir.join("bad.json");
    fs::write(&bad, "{\"name\": 1}").unwrap();
    let output = run(
        &mut docli_bin(),
        &["generate", "--input", bad.to_str().unwrap()],
    );
    assert_exit(&output, 2);
    assert_human_actionable(&output.stderr, "DOCLI.INPUT_INVALID", &["expected"]);
}

#[test]
fn sections_semantic_invalid_names_key() {
    let dir = unique_dir();
    let input = dir.join("invalid-sections.json");
    let html = dir.join("must-not-be-created");
    fs::write(
        &input,
        r#"{"name":"demo","sections":{"environment":[{"name":""}]}}"#,
    )
    .expect("write invalid model");
    let args = [
        "generate",
        "--input",
        input.to_str().unwrap(),
        "--html",
        html.to_str().unwrap(),
    ];

    let mut json_args = args.to_vec();
    json_args.push("--json");
    let output = run(&mut docli_bin(), &json_args);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(
        error["details"]["command_path"],
        serde_json::json!(["demo"])
    );
    assert_eq!(error["details"]["kind"], "empty_field");
    let issue_message = error["details"]["message"].as_str().expect("issue message");
    assert!(issue_message.contains("sections.environment"));
    assert_eq!(error["details"].as_object().unwrap().len(), 3);
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
    assert!(!html.exists(), "invalid model wrote {}", html.display());

    let output = run(&mut docli_bin(), &args);
    assert_exit(&output, 2);
    assert_human_actionable(
        &output.stderr,
        "DOCLI.INPUT_INVALID",
        &["sections.environment", "must not be empty"],
    );
    assert!(!html.exists(), "invalid model wrote {}", html.display());
}

#[test]
fn generate_rejects_malformed_see_also_and_invalid_links() {
    for (label, model, expected_path, expected_kind) in [
        (
            "root shape",
            r#"{"name":"demo","see_also":"wrong"}"#,
            serde_json::json!(["demo"]),
            "invalid_shape",
        ),
        (
            "nested shape",
            r#"{"name":"demo","subcommands":[{"name":"run","see_also":{}}]}"#,
            serde_json::json!(["demo", "run"]),
            "invalid_shape",
        ),
        (
            "root link",
            r#"{"name":"demo","see_also":[{"href":"ftp://example.test/guide"}]}"#,
            serde_json::json!(["demo"]),
            "invalid_link",
        ),
        (
            "nested link",
            r#"{"name":"demo","subcommands":[{"name":"run","see_also":[{}]}]}"#,
            serde_json::json!(["demo", "run"]),
            "invalid_link",
        ),
    ] {
        let dir = unique_dir();
        let input = dir.join("model.json");
        let html = dir.join("must-not-be-created");
        fs::write(&input, model).expect("write model");
        let output = run(
            &mut docli_bin(),
            &[
                "generate",
                "--input",
                input.to_str().expect("input path"),
                "--html",
                html.to_str().expect("output path"),
                "--json",
            ],
        );
        let error = assert_failure(
            output.status.code(),
            &parse_envelope(&output.stdout),
            2,
            "validation",
            "DOCLI.INPUT_INVALID",
        );
        assert_eq!(error["details"]["command_path"], expected_path, "{label}");
        assert_eq!(error["details"]["kind"], expected_kind, "{label}");
        assert!(
            error["details"]["message"]
                .as_str()
                .unwrap()
                .contains("see_also"),
            "{label}: {}",
            error["details"]["message"]
        );
        assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
        assert!(!html.exists(), "{label} validation wrote output");
    }
}

#[test]
fn reserved_shape_invalid_root_and_nested_json_and_human() {
    let dir = unique_dir();
    for (label, json, path) in [
        (
            "root",
            r#"{"name":"demo","sections":null}"#,
            serde_json::json!(["demo"]),
        ),
        (
            "nested",
            r#"{"name":"demo","subcommands":[{"name":"run","sections":{"environment":{}}}]}"#,
            serde_json::json!(["demo", "run"]),
        ),
    ] {
        let input = dir.join(format!("{label}.json"));
        let html = dir.join(format!("{label}-out"));
        fs::write(&input, json).unwrap();
        let base = [
            "generate",
            "--input",
            input.to_str().unwrap(),
            "--html",
            html.to_str().unwrap(),
        ];
        let mut json_args = base.to_vec();
        json_args.push("--json");
        let output = run(&mut docli_bin(), &json_args);
        assert_exit(&output, 2);
        let error = assert_failure(
            output.status.code(),
            &parse_envelope(&output.stdout),
            2,
            "validation",
            "DOCLI.INPUT_INVALID",
        );
        assert_eq!(error["details"]["command_path"], path);
        assert_eq!(error["details"]["kind"], "invalid_shape");
        assert!(error["details"]["message"]
            .as_str()
            .unwrap()
            .contains("sections"));
        assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
        assert!(!html.exists());

        let output = run(&mut docli_bin(), &base);
        assert_exit(&output, 2);
        assert_human_actionable(&output.stderr, "DOCLI.INPUT_INVALID", &["sections"]);
        assert!(!html.exists());
    }
}

#[test]
fn see_also_reserved_resolved_href_rejected() {
    let dir = unique_dir();
    for (label, json, path) in [
        (
            "root",
            r##"{"name":"demo","see_also":[{"cli":"demo","command":["run"],"resolved_href":"#run"}]}"##,
            serde_json::json!(["demo"]),
        ),
        (
            "nested",
            r##"{"name":"demo","subcommands":[{"name":"run","see_also":[{"href":"https://example.test","resolved_href":"#run"}]}]}"##,
            serde_json::json!(["demo", "run"]),
        ),
    ] {
        let input = dir.join(format!("{label}.json"));
        let html = dir.join(format!("{label}-out"));
        fs::write(&input, json).unwrap();
        let output = run(
            &mut docli_bin(),
            &[
                "generate",
                "--input",
                input.to_str().unwrap(),
                "--html",
                html.to_str().unwrap(),
                "--json",
            ],
        );
        assert_exit(&output, 2);
        let error = assert_failure(
            output.status.code(),
            &parse_envelope(&output.stdout),
            2,
            "validation",
            "DOCLI.INPUT_INVALID",
        );
        assert_eq!(error["details"]["command_path"], path, "{label}");
        assert_eq!(error["details"]["kind"], "invalid_shape", "{label}");
        assert_eq!(error["details"].as_object().unwrap().len(), 3, "{label}");
        let message = error["details"]["message"].as_str().unwrap();
        assert!(message.contains("see_also"), "{label}: {message}");
        assert!(message.contains("resolved_href"), "{label}: {message}");
        assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
        assert!(!html.exists(), "{label} invalid input wrote output");
    }
}

#[test]
fn serde_cause_preserves_original_source_locations_and_duplicate_keys() {
    let dir = unique_dir();
    for (label, json, expected) in [
        (
            "type",
            r#"{"name": 1}"#,
            "invalid type: integer `1`, expected a string at line 1 column 10",
        ),
        ("missing", "{}", "missing field `name` at line 1 column 2"),
        (
            "duplicate",
            r#"{"name":"a","sections":{},"sections":{}}"#,
            "duplicate field `sections` at line 1 column 36",
        ),
    ] {
        let input = dir.join(format!("{label}.json"));
        fs::write(&input, json).unwrap();
        let output = run(
            &mut docli_bin(),
            &["generate", "--input", input.to_str().unwrap(), "--json"],
        );
        assert_exit(&output, 2);
        let error = assert_failure(
            output.status.code(),
            &parse_envelope(&output.stdout),
            2,
            "validation",
            "DOCLI.INPUT_INVALID",
        );
        assert_eq!(error["details"]["cause"], expected);
    }
}

#[test]
fn docli_output_not_found_single_html_json() {
    let dir = unique_dir();
    let missing = dir.join("no-html");
    let output = run(
        &mut docli_bin(),
        &["show", "--html", missing.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 3);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        3,
        "not_found",
        "DOCLI.OUTPUT_NOT_FOUND",
    );
    let index = missing.join("index.html");
    assert_eq!(
        error["details"]["artifacts"],
        serde_json::json!([{
            "path": index.to_string_lossy().as_ref(),
            "exists": false
        }])
    );
    assert!(error["suggested_action"]
        .as_str()
        .unwrap()
        .contains(index.to_string_lossy().as_ref()));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_output_not_found_html_and_markdown_json() {
    let dir = unique_dir();
    let html_dir = dir.join("html-missing");
    let md = dir.join("missing.md");
    let output = run(
        &mut docli_bin(),
        &[
            "show",
            "--html",
            html_dir.to_str().unwrap(),
            "--markdown",
            md.to_str().unwrap(),
            "--json",
        ],
    );
    assert_exit(&output, 3);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        3,
        "not_found",
        "DOCLI.OUTPUT_NOT_FOUND",
    );
    let artifacts = error["details"]["artifacts"].as_array().unwrap();
    assert_eq!(artifacts.len(), 2);
    assert!(artifacts.iter().all(|a| a["exists"] == false));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_output_not_found_human() {
    let dir = unique_dir();
    let missing = dir.join("no-html");
    let output = run(
        &mut docli_bin(),
        &["show", "--html", missing.to_str().unwrap()],
    );
    assert_exit(&output, 3);
    let index = missing.join("index.html");
    assert_human_actionable(
        &output.stderr,
        "DOCLI.OUTPUT_NOT_FOUND",
        &[index.to_string_lossy().as_ref()],
    );
}

#[test]
fn docli_io_generate_html_dir_not_writable_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let html_blocker = dir.join("blocker-file");
    fs::write(&html_blocker, "x").unwrap();
    let output = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            html_blocker.to_str().unwrap(),
            "--json",
        ],
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert!(error["details"]["cause"].as_str().is_some());
    assert!(error["details"].get("outputs_written").is_none());
    assert!(error["suggested_action"]
        .as_str()
        .unwrap()
        .contains("blocker-file"));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_io_generate_partial_write_lists_outputs_written_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let html_dir = dir.join("html");
    let blocker = dir.join("blocker-file");
    fs::write(&blocker, "x").unwrap();
    let markdown = blocker.join("out.md");
    let output = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            html_dir.to_str().unwrap(),
            "--markdown",
            markdown.to_str().unwrap(),
            "--json",
        ],
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert!(error["details"]["cause"]
        .as_str()
        .is_some_and(|cause| !cause.is_empty()));
    let written = error["details"]["outputs_written"]
        .as_array()
        .expect("partial write must list outputs_written");
    assert_eq!(written.len(), 1);
    assert_eq!(written[0]["kind"], "html");
    assert!(html_dir.join("index.html").is_file());
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_io_show_unreadable_index_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let html_dir = dir.join("html");
    let gen = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            html_dir.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(gen.status.code(), Some(0));
    let index = html_dir.join("index.html");
    fs::remove_file(&index).unwrap();
    fs::create_dir(&index).unwrap();
    let output = run(
        &mut docli_bin(),
        &["show", "--html", html_dir.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert!(error["details"]["cause"].as_str().is_some());
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_io_show_unreadable_index_human() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let html_dir = dir.join("html");
    run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            html_dir.to_str().unwrap(),
            "--json",
        ],
    );
    let index = html_dir.join("index.html");
    fs::remove_file(&index).unwrap();
    fs::create_dir(&index).unwrap();
    let output = run(
        &mut docli_bin(),
        &["show", "--html", html_dir.to_str().unwrap()],
    );
    assert_exit(&output, 4);
    assert_human_actionable(&output.stderr, "DOCLI.IO", &["index.html"]);
}

#[test]
fn docli_template_invalid_validate_json() {
    let dir = unique_dir();
    fs::write(dir.join("template.toml"), "id = [\n").unwrap();
    let output = run(
        &mut docli_bin(),
        &["templates", "validate", dir.to_str().unwrap(), "--json"],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.TEMPLATE_INVALID",
    );
    let cause = error["details"]["cause"].as_str().expect("cause");
    assert!(cause.contains("template.toml"), "cause was {cause}");
    assert_eq!(error["details"].as_object().expect("object").len(), 1);
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("templates validate"), "action was {action}");
    assert!(
        action.contains(dir.to_string_lossy().as_ref()),
        "action was {action}"
    );
    assert!(!error["message"].as_str().unwrap().is_empty());
    assert_eq!(
        error["docs"],
        "https://github.com/randlee/docli/blob/develop/docs/requirements.md"
    );
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_templates_show_unknown_bundled_id_json() {
    let output = run(
        &mut docli_bin(),
        &["templates", "show", "not-a-bundled-pack", "--json"],
    );
    assert_template_not_found(&output, "not-a-bundled-pack");
}

#[test]
fn docli_template_not_found_unknown_id_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let mut cmd = docli_bin();
    cmd.current_dir(&dir);
    let output = run(
        &mut cmd,
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--template",
            "not-a-bundled-pack",
            "--json",
        ],
    );
    assert_template_not_found(&output, "not-a-bundled-pack");
    assert!(!dir.join("site/cli").exists());
}

#[test]
fn docli_template_not_found_unknown_id_human() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let output = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--template",
            "not-a-bundled-pack",
        ],
    );
    assert_exit(&output, 3);
    assert_human_actionable(
        &output.stderr,
        "DOCLI.TEMPLATE_NOT_FOUND",
        &["not-a-bundled-pack", "templates list"],
    );
}

#[test]
fn docli_usage_preview_with_html_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let html = dir.join("out");
    let mut cmd = docli_bin();
    cmd.current_dir(&dir);
    let output = run(
        &mut cmd,
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--preview",
            "--html",
            html.to_str().unwrap(),
            "--json",
        ],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.USAGE",
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("--preview"), "action was {action}");
    assert!(action.contains("--html"), "action was {action}");
    assert_eq!(error["details"]["cause"], action);
    assert!(!html.join("index.html").exists());
    assert!(!dir.join("site/cli").exists());
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_theme_json() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let output = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            dir.join("out").to_str().unwrap(),
            "--theme",
            "not-json",
            "--json",
        ],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    let cause = error["details"]["cause"].as_str().expect("cause");
    assert!(!cause.is_empty());
    assert_eq!(error["details"].as_object().expect("object").len(), 1);
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("--theme"), "action was {action}");
    assert!(action.contains(cause), "action was {action}");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

fn assert_template_not_found(output: &std::process::Output, template: &str) {
    assert_exit(output, 3);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        3,
        "not_found",
        "DOCLI.TEMPLATE_NOT_FOUND",
    );
    assert_eq!(
        error["details"],
        serde_json::json!({ "template": template })
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains("templates list"), "action was {action}");
    assert!(action.contains(template), "action was {action}");
    assert!(!error["message"].as_str().unwrap().is_empty());
    assert_eq!(
        error["docs"],
        "https://github.com/randlee/docli/blob/develop/docs/requirements.md"
    );
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_template_invalid_validate_human() {
    let dir = unique_dir();
    fs::write(dir.join("template.toml"), "id = [\n").unwrap();
    let output = run(
        &mut docli_bin(),
        &["templates", "validate", dir.to_str().unwrap()],
    );
    assert_exit(&output, 2);
    assert_human_actionable(
        &output.stderr,
        "DOCLI.TEMPLATE_INVALID",
        &["templates validate", "template.toml"],
    );
}

#[test]
fn docli_internal_error_body_contract() {
    let body = docli::contract::ErrorBody::internal("serialization failed");
    assert_eq!(body.code, docli::contract::ErrorCode::Internal);
    assert!(!body.message.is_empty());
    assert!(!body.suggested_action.is_empty());
    assert_eq!(body.details["cause"], "serialization failed");
    let envelope = docli::contract::Envelope::<()>::failure(body);
    assert_eq!(envelope.exit_code(), docli::contract::EXIT_INTERNAL);
    let json = serde_json::to_value(&envelope).unwrap();
    assert_failure(
        Some(envelope.exit_code()),
        &json,
        1,
        "internal",
        "DOCLI.INTERNAL",
    );
}

#[test]
fn docli_success_json_still_single_envelope() {
    let dir = unique_dir();
    let model = write_demo_model(&dir);
    let output = run(
        &mut docli_bin(),
        &[
            "generate",
            "--input",
            model.to_str().unwrap(),
            "--html",
            dir.join("out").to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(output.status.code(), Some(0));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
    assert_success(&parse_envelope(&output.stdout));
}

#[test]
fn docli_stdin_empty_is_input_invalid() {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = docli_bin()
        .args(["generate", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    child.stdin.take().unwrap().write_all(b"").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(error["details"], serde_json::json!({}));
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_io_dotnet_project_subprocess_failure_json() {
    let dir = unique_dir();
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project(
        &dir,
        &[
            ("DOCLI_FAKE_EXIT", "2"),
            ("DOCLI_FAKE_STDERR", "export host failed"),
        ],
        &csproj,
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert_eq!(error["message"], "docli-dotnet project exited 2");
    assert_eq!(error["details"]["cause"], "export host failed");
    assert!(error["details"].get("outputs_written").is_none());
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains(csproj.to_str().unwrap()), "{action}");
    assert!(action.contains("--dotnet-project"), "{action}");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn schema_diff_breaking_and_unknown_gates() {
    let root = unique_dir();
    let old = root.join("old");
    let new = root.join("new");
    fs::create_dir_all(old.join("demo")).unwrap();
    fs::create_dir_all(new.join("demo")).unwrap();
    let before = r#"{"name":"demo","tables":[{"name":"widgets","type":"table","columns":[{"name":"id","type":"int","nullable":true}]}]}"#;
    let after = r#"{"name":"demo","tables":[{"name":"widgets","type":"table","columns":[{"name":"id","type":"int","nullable":false}]}]}"#;
    fs::write(old.join("demo/sqlite.tbls.json"), before).unwrap();
    fs::write(new.join("demo/sqlite.tbls.json"), after).unwrap();
    let output = run(
        &mut docli_bin(),
        &[
            "diff",
            "--kind",
            "schema",
            "--old",
            old.to_str().unwrap(),
            "--new",
            new.to_str().unwrap(),
            "--fail-on",
            "breaking",
            "--json",
        ],
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.DIFF_GATE_FAILED",
    );
    assert_eq!(error["details"]["summary"]["breaking"], 1);
    assert_eq!(
        error["details"]["report"]["changes"][0]["rule"],
        "SCHEMA.COLUMN.NULLABLE_TIGHTENED"
    );
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_dotnet_project_exit_empty_json() {
    let dir = unique_dir();
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project(
        &dir,
        &[
            ("DOCLI_FAKE_EXIT", "2"),
            (
                "DOCLI_FAKE_STDERR",
                "docli-dotnet: empty export stdout: export-host.csproj",
            ),
        ],
        &csproj,
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(
        error["message"],
        "docli-dotnet project returned empty stdout"
    );
    assert_eq!(
        error["details"]["cause"],
        "docli-dotnet: empty export stdout: export-host.csproj"
    );
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains(csproj.to_str().unwrap()), "{action}");
    assert!(action.contains("--dotnet-project"), "{action}");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_dotnet_project_exit_parse_json() {
    let dir = unique_dir();
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project(
        &dir,
        &[
            ("DOCLI_FAKE_EXIT", "2"),
            (
                "DOCLI_FAKE_STDERR",
                "docli-dotnet: json parse failed: unexpected token",
            ),
        ],
        &csproj,
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(
        error["message"],
        "docli-dotnet project stdout is not CliModel JSON"
    );
    assert_eq!(
        error["details"]["cause"],
        "docli-dotnet: json parse failed: unexpected token"
    );
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_io_dotnet_project_non_validation_exit_stays_io() {
    let dir = unique_dir();
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project(
        &dir,
        &[
            ("DOCLI_FAKE_EXIT", "1"),
            (
                "DOCLI_FAKE_STDERR",
                "docli-dotnet: json parse failed: unexpected token",
            ),
        ],
        &csproj,
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert_eq!(error["message"], "docli-dotnet project exited 1");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn docli_input_invalid_dotnet_project_stdout_json() {
    let dir = unique_dir();
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project(
        &dir,
        &[("DOCLI_FAKE_EXIT", "0"), ("DOCLI_FAKE_STDOUT", "not-json")],
        &csproj,
    );
    assert_exit(&output, 2);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(
        error["message"],
        "docli-dotnet project stdout is not CliModel JSON"
    );
    let cause = error["details"]["cause"].as_str().expect("serde cause");
    assert!(cause.contains("expected"), "{cause}");
    assert_eq!(error["details"].as_object().expect("details").len(), 1);
    let action = error["suggested_action"].as_str().unwrap();
    assert!(action.contains(csproj.to_str().unwrap()), "{action}");
    assert!(action.contains("--dotnet-project"), "{action}");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

#[test]
fn dotnet_project_rejects_reserved_see_also_shape_and_semantics_before_writes() {
    for (label, json, expected_path, expected_kind) in [
        (
            "shape",
            r#"{"name":"sample","subcommands":[{"name":"run","see_also":null}]}"#,
            serde_json::json!(["sample", "run"]),
            "invalid_shape",
        ),
        (
            "semantic",
            r#"{"name":"sample","see_also":[{"href":"javascript:alert(1)"}]}"#,
            serde_json::json!(["sample"]),
            "invalid_link",
        ),
    ] {
        let dir = unique_dir();
        install_fake_docli_dotnet(&dir);
        let csproj = dir.join("export-host.csproj");
        let output_dir = dir.join("generated");
        let mut command = docli_bin();
        let mut paths = vec![dir.clone()];
        if let Some(existing) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&existing));
        }
        command.env("PATH", std::env::join_paths(paths).expect("join PATH"));
        command.env("DOCLI_FAKE_STDOUT", json);
        let output = run(
            &mut command,
            &[
                "generate",
                "--dotnet-project",
                csproj.to_str().expect("csproj path"),
                "--html",
                output_dir.to_str().expect("output path"),
                "--json",
            ],
        );

        assert_exit(&output, 2);
        let error = assert_failure(
            output.status.code(),
            &parse_envelope(&output.stdout),
            2,
            "validation",
            "DOCLI.INPUT_INVALID",
        );
        assert_eq!(error["details"]["command_path"], expected_path, "{label}");
        assert_eq!(error["details"]["kind"], expected_kind, "{label}");
        assert!(
            error["details"]["message"]
                .as_str()
                .unwrap()
                .contains("see_also"),
            "{label}: {}",
            error["details"]["message"]
        );
        assert!(error["suggested_action"]
            .as_str()
            .unwrap()
            .contains("--dotnet-project"));
        assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
        assert!(!output_dir.exists(), "{label} validation wrote output");
    }
}

#[cfg(unix)]
#[test]
fn docli_io_dotnet_project_skips_non_executable_on_path() {
    use std::os::unix::fs::PermissionsExt;

    let dir = unique_dir();
    let stale = dir.join("stale");
    fs::create_dir(&stale).expect("stale dir");
    let stale_bin = stale.join("docli-dotnet");
    fs::write(&stale_bin, "not-a-tool").expect("stale file");
    let mut mode = fs::metadata(&stale_bin).expect("meta").permissions();
    mode.set_mode(0o644);
    fs::set_permissions(&stale_bin, mode).expect("chmod");
    install_fake_docli_dotnet(&dir);
    let csproj = dir.join("export-host.csproj");
    let output = run_generate_dotnet_project_from(
        &[stale, dir.clone()],
        &[
            ("DOCLI_FAKE_EXIT", "2"),
            ("DOCLI_FAKE_STDERR", "export host failed"),
        ],
        &csproj,
    );
    assert_exit(&output, 4);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        4,
        "dependency",
        "DOCLI.IO",
    );
    assert_eq!(error["message"], "docli-dotnet project exited 2");
    assert_eq!(error["details"]["cause"], "export host failed");
    assert_ne!(error["message"], "failed to start docli-dotnet");
    assert_json_mode_stdout_only_envelope(&output.stdout, &output.stderr);
}

fn run_generate_dotnet_project(
    fake_dir: &std::path::Path,
    env: &[(&str, &str)],
    csproj: &std::path::Path,
) -> std::process::Output {
    let paths = vec![fake_dir.to_path_buf()];
    run_generate_dotnet_project_from(&paths, env, csproj)
}

fn run_generate_dotnet_project_from(
    path_dirs: &[std::path::PathBuf],
    env: &[(&str, &str)],
    csproj: &std::path::Path,
) -> std::process::Output {
    let mut command = docli_bin();
    let mut paths = path_dirs.to_vec();
    if let Some(existing) = std::env::var_os("PATH") {
        paths.extend(std::env::split_paths(&existing));
    }
    command.env("PATH", std::env::join_paths(paths).expect("join PATH"));
    for (key, value) in env {
        command.env(key, value);
    }
    run(
        &mut command,
        &[
            "generate",
            "--dotnet-project",
            csproj.to_str().expect("utf8 csproj"),
            "--json",
        ],
    )
}

/// Writes a `docli-dotnet` executable whose stdout, stderr, and exit come from
/// `DOCLI_FAKE_STDOUT`, `DOCLI_FAKE_STDERR`, and `DOCLI_FAKE_EXIT`.
fn install_fake_docli_dotnet(dir: &std::path::Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let path = dir.join("docli-dotnet");
        fs::write(
            &path,
            "#!/bin/sh\n\
             if [ -n \"${DOCLI_FAKE_STDERR:-}\" ]; then\n\
               printf '%s' \"$DOCLI_FAKE_STDERR\" >&2\n\
             fi\n\
             if [ -n \"${DOCLI_FAKE_STDOUT:-}\" ]; then\n\
               printf '%s' \"$DOCLI_FAKE_STDOUT\"\n\
             fi\n\
             exit \"${DOCLI_FAKE_EXIT:-0}\"\n",
        )
        .expect("write fake docli-dotnet");
        let mut permissions = fs::metadata(&path).expect("fake metadata").permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).expect("chmod fake docli-dotnet");
    }
    #[cfg(windows)]
    {
        let source = dir.join("fake_docli_dotnet.rs");
        fs::write(
            &source,
            "fn main() {\n\
             if let Ok(text) = std::env::var(\"DOCLI_FAKE_STDERR\") {\n\
             eprint!(\"{text}\");\n\
             }\n\
             if let Ok(text) = std::env::var(\"DOCLI_FAKE_STDOUT\") {\n\
             print!(\"{text}\");\n\
             }\n\
             let code = std::env::var(\"DOCLI_FAKE_EXIT\")\n\
             .ok()\n\
             .and_then(|value| value.parse::<i32>().ok())\n\
             .unwrap_or(0);\n\
             std::process::exit(code);\n\
             }\n",
        )
        .expect("write fake docli-dotnet source");
        let exe = dir.join("docli-dotnet.exe");
        let compiled = std::process::Command::new("rustc")
            .arg(&source)
            .arg("-o")
            .arg(&exe)
            .output()
            .expect("run rustc to build fake docli-dotnet");
        assert!(
            compiled.status.success(),
            "rustc failed to build fake docli-dotnet\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&compiled.stdout),
            String::from_utf8_lossy(&compiled.stderr)
        );
    }
}

#[test]
fn docli_show_index_reports_missing_pages_and_rejects_invalid_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let index = dir.path().join("index.html");
    fs::write(dir.path().join("present.html"), "present").unwrap();
    fs::write(&index, r#"<script id="docli-site" type="application/json">{"pages":[{"file":"present.html"},{"file":"missing.html"}]}</script>"#).unwrap();
    let output = run(
        &mut docli_bin(),
        &["show", "--html", dir.path().to_str().unwrap(), "--json"],
    );
    let envelope = parse_envelope(&output.stdout);
    let error = assert_failure(
        output.status.code(),
        &envelope,
        3,
        "not_found",
        "DOCLI.OUTPUT_NOT_FOUND",
    );
    let artifacts = error["details"]["artifacts"].as_array().unwrap();
    assert_eq!(artifacts.len(), 3);
    assert_eq!(artifacts[0]["exists"], true);
    assert_eq!(artifacts[1]["exists"], true);
    assert_eq!(artifacts[2]["exists"], false);
    assert!(artifacts[2]["path"]
        .as_str()
        .unwrap()
        .ends_with("missing.html"));
    for payload in ["invalid json", r#"{"pages":[{"file":"../escape.html"}]}"#] {
        fs::write(
            &index,
            format!("<script id=\"docli-site\">{payload}</script>"),
        )
        .unwrap();
        let output = run(
            &mut docli_bin(),
            &["show", "--html", dir.path().to_str().unwrap(), "--json"],
        );
        let envelope = parse_envelope(&output.stdout);
        let error = assert_failure(output.status.code(), &envelope, 4, "dependency", "DOCLI.IO");
        assert!(error["message"]
            .as_str()
            .unwrap()
            .contains("invalid site manifest"));
        assert!(error["suggested_action"]
            .as_str()
            .unwrap()
            .contains("Regenerate"));
        assert!(!error["details"]["cause"].as_str().unwrap().is_empty());
    }
}

#[test]
fn strict_links_report_unresolved_targets_before_writing() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("model.json");
    let output_dir = dir.path().join("out");
    fs::write(
        &input,
        r#"{"name":"alpha","see_also":[{"cli":"beta","command":["run"]}]}"#,
    )
    .unwrap();
    let args = [
        "generate",
        "--input",
        input.to_str().unwrap(),
        "--html",
        output_dir.to_str().unwrap(),
    ];
    let mut strict = args.to_vec();
    strict.extend(["--strict-links", "--json"]);
    let output = run(&mut docli_bin(), &strict);
    let error = assert_failure(
        output.status.code(),
        &parse_envelope(&output.stdout),
        2,
        "validation",
        "DOCLI.INPUT_INVALID",
    );
    assert_eq!(
        error["details"],
        serde_json::json!({"unresolved_links":[{"from":"alpha","cli":"beta","command":["run"]}]})
    );
    assert!(output.stderr.is_empty());
    assert!(!output_dir.exists());
    let nonstrict = run(&mut docli_bin(), &args);
    assert_eq!(nonstrict.status.code(), Some(0));
    let nonstrict_stderr = String::from_utf8(nonstrict.stderr).unwrap();
    fs::remove_dir_all(&output_dir).unwrap();
    let mut strict_human = args.to_vec();
    strict_human.push("--strict-links");
    let strict = run(&mut docli_bin(), &strict_human);
    assert_eq!(strict.status.code(), Some(2));
    let strict_stderr = String::from_utf8(strict.stderr).unwrap();
    assert_eq!(
        strict_stderr
            .lines()
            .filter(|line| line.starts_with("unresolved link:"))
            .collect::<Vec<_>>(),
        nonstrict_stderr.lines().collect::<Vec<_>>()
    );
    assert!(!output_dir.exists());
}
