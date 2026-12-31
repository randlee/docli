#![cfg(feature = "render")]

//! Byte-lock both renderers against `fixtures/contract/`.

#[path = "common/dense_argument_scroll.rs"]
mod dense_argument_scroll;
#[path = "common/identifier_layout.rs"]
mod identifier_layout;
#[path = "common/strict_json.rs"]
mod strict_json;

use dense_argument_scroll::RULE;

use std::fs;
use std::path::PathBuf;

use docli::CliModel;
use serde_json::Value;

fn fixture_path(name: &str) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("fixtures/contract");
    path.push(name);
    path
}

fn read_fixture(name: &str) -> String {
    fs::read_to_string(fixture_path(name)).unwrap_or_else(|err| panic!("read {name}: {err}"))
}

fn command_count(model: &CliModel) -> usize {
    1 + model.subcommands.iter().map(command_count).sum::<usize>()
}

fn assert_inline_assets(html: &str) {
    let lower = html.to_ascii_lowercase();
    for key in ["href=", "src="] {
        let mut rest = lower.as_str();
        while let Some(index) = rest.find(key) {
            let after = &rest[index + key.len()..];
            let value = after.trim_start_matches([' ', '"', '\'']);
            let end = value.find(['"', '\'', ' ', '>']).unwrap_or(value.len());
            let url = value[..end].split('?').next().unwrap_or("");
            assert!(
                !url.ends_with(".css") && !url.ends_with(".js"),
                "external asset in {key}{url}"
            );
            rest = &rest[index + key.len()..];
        }
    }
}

fn assert_markdown_sections(model: &CliModel, path: &str, markdown: &str) {
    assert!(
        markdown.contains(&format!("`{path}`")),
        "missing section for {path}"
    );
    for sub in &model.subcommands {
        assert_markdown_sections(sub, &format!("{path} {}", sub.name), markdown);
    }
}

fn embedded_json(html: &str, id: &str) -> Value {
    let opening = format!("<script id=\"{id}\" type=\"application/json\">");
    let start = html.find(&opening).expect("embedded JSON script") + opening.len();
    let end = start + html[start..].find("</script>").expect("docli-data end");
    serde_json::from_str(&html[start..end]).expect("embedded model JSON")
}

fn embedded_model(html: &str) -> Value {
    embedded_json(html, "docli-data")
}

fn remove_see_also_fields(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("see_also");
            for value in object.values_mut() {
                remove_see_also_fields(value);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(remove_see_also_fields),
        _ => {}
    }
}

fn remove_error_catalog_fields(value: &mut Value) {
    match value {
        Value::Object(object) => {
            object.remove("error_catalog");
            for value in object.values_mut() {
                remove_error_catalog_fields(value);
            }
        }
        Value::Array(values) => values.iter_mut().for_each(remove_error_catalog_fields),
        _ => {}
    }
}

fn strip_json_payload(html: &str, id: &str) -> String {
    let mut output = html.to_owned();
    let opening = format!("<script id=\"{id}\" type=\"application/json\">");
    let start = output.find(&opening).expect("JSON script") + opening.len();
    let end = start + output[start..].find("</script>").expect("JSON script end");
    output.replace_range(start..end, "");
    output
}

fn strip_see_also_runtime(html: &str) -> String {
    let mut output = html.to_owned();
    let start = output
        .find("  function appendSeeAlso(node, target) {")
        .expect("see-also renderer");
    let end = start
        + output[start..]
            .find("\n  function show(node, notice) {")
            .expect("next renderer function");
    output.replace_range(start..end, "");
    output = output.replace(
        "\n\n\n  function show(node, notice) {",
        "\n\n  function show(node, notice) {",
    );
    assert_eq!(
        output
            .matches("    appendSeeAlso(node, detailEl);\n")
            .count(),
        1
    );
    output = output.replace("    appendSeeAlso(node, detailEl);\n", "");
    output
}

/// The pre-e.8 snapshot is consumed by this compatibility test to catch unrelated
/// output drift; retire it together with this test when the e.8 delta is no longer gated.
#[test]
fn contract_golden_diff_is_limited_to_see_also_and_identifier_layout() {
    let before = read_fixture("index.pre-e8.html");
    let after = read_fixture("index.html");
    // This bug fix moves only the default two-pane breakpoint so a narrow
    // desktop CLI route stacks its navigation before its wide argument table.
    // The 761px browser route check covers that deliberate CSS change; keep
    // this e.8 compatibility comparison focused on the e.8 output delta.
    assert_eq!(after.matches("@media (max-width:900px)").count(), 1);
    let after = after.replacen("@media (max-width:900px)", "@media (max-width:760px)", 1);
    let mut before_model = embedded_model(&before);
    let mut after_model = embedded_model(&after);
    remove_see_also_fields(&mut before_model);
    remove_see_also_fields(&mut after_model);
    remove_error_catalog_fields(&mut before_model);
    remove_error_catalog_fields(&mut after_model);
    assert_eq!(
        before_model, after_model,
        "the e.8 projection changed model data"
    );
    assert_eq!(
        embedded_json(&before, "docli-search"),
        embedded_json(&after, "docli-search"),
        "the e.8 change modified search data"
    );

    let before = strip_json_payload(&before, "docli-data");
    // #111 adds a card-local scrollport for unusually dense argument tables;
    // keep this historical e.8 comparison focused on the e.8 projection delta.
    assert!(after.contains(RULE), "contract output scroll rule");
    let after = after.replace(&format!("{RULE}\n"), "");
    let after = strip_json_payload(
        &identifier_layout::without_identifier_layout(&after, true, false),
        "docli-data",
    );
    assert_eq!(before, strip_see_also_runtime(&after));
}

#[test]
fn contract_fixtures_match_renderer_bytes() {
    let model: CliModel = serde_json::from_str(&read_fixture("model.json")).expect("model");
    let html = docli::render::html::render(&model);
    let markdown = docli::render::markdown::render(&model);

    let commands = command_count(&model);
    assert_eq!(
        html.matches("class=\"docli-caret\"").count(),
        commands,
        "each command needs a caret button"
    );
    assert_eq!(
        html.matches("class=\"docli-cmd\"").count(),
        commands,
        "each command needs a command button"
    );
    assert_eq!(
        html.matches("</button><button type=\"button\" class=\"docli-cmd\"")
            .count(),
        commands,
        "caret and command buttons must be siblings"
    );
    assert!(html.contains("id=\"docli-default-pack\""));
    assert!(html.contains("id=\"docli-data\""));
    assert!(html.contains("id=\"docli-search\""));
    assert!(html.contains("<style"));
    assert!(html.contains("<script"));
    assert_eq!(html.matches("class=\"pane\"").count(), 2);
    assert!(html.contains(
        "[\"Name\", \"Short\", \"Value\", \"Required\", \"Default\", \"Choices\", \"Description\"]"
    ));
    assert_inline_assets(&html);
    assert_markdown_sections(&model, &model.name, &markdown);

    let baseline = read_fixture("index.html");
    for id in ["docli-data", "docli-search"] {
        assert_eq!(
            embedded_json(&html, id),
            embedded_json(&baseline, id),
            "{id} changed JSON values"
        );
    }
    strict_json::assert_legacy_page(&html, &baseline);
    assert_eq!(markdown, read_fixture("manual.md"));
}

#[test]
fn search_json_escapes_hostile_terms_without_changing_their_values() {
    let hostile = "</script><!--&\u{2028}\u{2029}";
    let model: CliModel = serde_json::from_value(serde_json::json!({
        "name": "demo", "options": [{"name": hostile}]
    }))
    .unwrap();
    let html = docli::render::html::render(&model);
    let marker = "<script id=\"docli-search\" type=\"application/json\">";
    let start = html.find(marker).expect("search script") + marker.len();
    let end = start + html[start..].find("</script>").expect("search closing tag");
    let payload = &html[start..end];
    for raw in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
        assert!(!payload.contains(raw), "search JSON contains {raw:?}");
    }
    let entries: Vec<docli::SearchEntry> = serde_json::from_str(payload).unwrap();
    assert!(entries[0].terms.iter().any(|term| term == hostile));
}
