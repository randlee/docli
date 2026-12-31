#![cfg(feature = "render")]

use std::fs;
use std::path::PathBuf;

use docli::render::markdown;
use docli::schema::CliModel;
use docli::templates::{render_pack, resolve_pack, BundledPackId, TemplateRef, ThemeMap};
use serde_json::Value;

#[path = "common/dense_argument_scroll.rs"]
mod dense_argument_scroll;

const SECTION_MODEL: &str = r#"{
  "name":"demo",
  "description":"CLI sections",
  "arguments":[{"name":"input","help":"input path"}],
  "options":[{"name":"verbose","long":"--verbose","help":"more output"}],
  "sections":{
    "environment":[{"name":"DEMO_CONFIG","description":"config | path","option":"--config"}],
    "exit_codes":[{"code":7,"meaning":"partial result"}],
    "error_codes":[{"code":"DEMO.INVALID","meaning":"invalid <input> & values","exit_code":2}]
  }
}"#;

fn repo_path(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn all_packs() -> [(&'static str, TemplateRef); 4] {
    [
        ("default", TemplateRef::bundled(BundledPackId::Default)),
        ("cli-doc", TemplateRef::bundled(BundledPackId::CliDoc)),
        (
            "quarto-docs",
            TemplateRef::dir(repo_path("templates/html/quarto-docs")),
        ),
        (
            "fancytree-nav",
            TemplateRef::dir(repo_path("templates/html/fancytree-nav")),
        ),
    ]
}

fn embedded_model(html: &str) -> Value {
    let start = html.find("id=\"docli-data\"").expect("model script tag");
    let start = html[start..].find('>').expect("model script opening") + start + 1;
    let end = html[start..]
        .find("</script>")
        .map(|offset| offset + start)
        .expect("model script close");
    serde_json::from_str(&html[start..end]).expect("embedded model JSON")
}

#[test]
fn all_packs_embed_section_data_and_ordered_table_dom_logic() {
    let model: CliModel = serde_json::from_str(SECTION_MODEL).expect("section model");
    let expected = ["Environment", "Exit codes", "Error codes"];
    for (id, reference) in all_packs() {
        let pack = resolve_pack(&reference).unwrap_or_else(|err| panic!("{id}: {err}"));
        let html = render_pack(
            &pack,
            &model,
            &ThemeMap::new(),
            &docli::templates::RenderContext::default(),
        )
        .unwrap_or_else(|err| panic!("{id}: {err}"));
        let data = embedded_model(&html);
        assert_eq!(data["sections"]["environment"][0]["name"], "DEMO_CONFIG");
        assert_eq!(data["sections"]["exit_codes"][0]["code"], 7);
        assert_eq!(data["sections"]["error_codes"][0]["code"], "DEMO.INVALID");
        assert!(
            html.contains("function appendReservedSections(node, target)"),
            "{id}"
        );
        assert!(
            html.contains("card.dataset.section = definition.key"),
            "{id}"
        );
        assert!(
            html.contains("table.className = \"docli-section-table\""),
            "{id}"
        );
        assert!(html.contains("cell.dataset.label = label"), "{id}");
        assert!(
            html.contains(
                "definition.columns.forEach(([label]) => header.append(el(\"th\", label)))"
            ),
            "{id}"
        );
        for column in [
            "[[\"Name\", \"name\"], [\"Description\", \"description\"], [\"Option\", \"option\"]]",
            "[[\"Code\", \"code\"], [\"Meaning\", \"meaning\"]]",
            "[[\"Code\", \"code\"], [\"Meaning\", \"meaning\"], [\"Exit code\", \"exit_code\"]]",
        ] {
            assert!(
                html.contains(column),
                "{id} missing section columns {column}"
            );
        }
        if id != "cli-doc" {
            assert!(
                html.contains("table.className = \"docli-argument-table\""),
                "{id} argument table is not scoped"
            );
        }
        assert!(
            html.contains("if (!Array.isArray(items) || items.length === 0) return;"),
            "{id}"
        );
        let script = &html[html.find("function appendReservedSections").unwrap()..];
        let mut previous = 0;
        for heading in expected {
            let position = script
                .find(&format!("title: \"{heading}\""))
                .unwrap_or_else(|| panic!("{id} script has no {heading:?} section"));
            assert!(position >= previous, "{id} section order changed");
            previous = position;
        }
        let search: Vec<docli::SearchEntry> = docli::search_index(&model);
        assert!(docli::matching_anchors(&search, "DEMO_CONFIG").contains("demo"));
        assert!(docli::matching_anchors(&search, "DEMO.INVALID").contains("demo"));
    }
}

#[test]
fn fancytree_bundle_ends_with_the_current_app_source() {
    let app = fs::read(repo_path("templates/html/fancytree-nav/docli-app.js"))
        .expect("read fancytree app source");
    let bundle = fs::read(repo_path("templates/html/fancytree-nav/script.js"))
        .expect("read fancytree bundle");
    assert!(
        bundle.ends_with(&app),
        "fancytree script.js must end with docli-app.js byte-for-byte; rebuild it with build-script.sh"
    );
}

#[test]
fn empty_sections_are_absent_and_markdown_cells_are_escaped() {
    let empty: CliModel = serde_json::from_str(r#"{"name":"empty"}"#).unwrap();
    for (id, reference) in all_packs() {
        let pack = resolve_pack(&reference).unwrap_or_else(|err| panic!("{id}: {err}"));
        let html = render_pack(
            &pack,
            &empty,
            &ThemeMap::new(),
            &docli::templates::RenderContext::default(),
        )
        .unwrap_or_else(|err| panic!("{id}: {err}"));
        let embedded = embedded_model(&html);
        for key in ["environment", "exit_codes", "error_codes"] {
            assert_eq!(
                embedded["sections"][key],
                serde_json::json!([]),
                "{id}:{key}"
            );
        }
        let empty_markdown = markdown::render(&empty);
        for heading in ["### Environment", "### Exit codes", "### Error codes"] {
            assert!(
                !empty_markdown.contains(heading),
                "{id} rendered empty {heading}"
            );
        }
        assert!(
            html.contains("items.length === 0) return;"),
            "{id} empty guard"
        );
    }

    let model: CliModel = serde_json::from_str(
        r#"{"name":"demo","sections":{"environment":[{"name":"A | B","description":"<img src=x>& *bold*","option":"--config"}],"exit_codes":[{"code":7,"meaning":"partial | result"}],"error_codes":[{"code":"DEMO.INVALID","meaning":"invalid `input` & data","exit_code":2}]}}"#,
    )
    .unwrap();
    let text = markdown::render(&model);
    let environment = text.find("### Environment").expect("environment heading");
    let exit_codes = text.find("### Exit codes").expect("exit-codes heading");
    let error_codes = text.find("### Error codes").expect("error-codes heading");
    assert!(environment < exit_codes && exit_codes < error_codes);
    assert!(
        text[environment..].contains("| A \\| B | &lt;img src=x&gt;&amp; \\*bold\\* | --config |")
    );
    assert!(text.contains("| 7 | partial \\| result |"));
    assert!(text.contains("| DEMO.INVALID | invalid \\`input\\` &amp; data | 2 |"));
    assert!(!text.contains("<img src=x>"));
    assert!(!text.contains("**bold**"));
}

#[test]
fn mobile_desktop_and_print_table_contracts_are_static_and_scoped() {
    for (id, reference) in all_packs() {
        let pack = resolve_pack(&reference).unwrap_or_else(|err| panic!("{id}: {err}"));
        let css: String = pack
            .style_template
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let expected_breakpoint = match id {
            "default" => "@media (max-width:900px){main{display:block}",
            "cli-doc" => "@media (max-width:760px){.cli-doc-columns{display:block}",
            "quarto-docs" | "fancytree-nav" => "@media screen and (max-width:760px) {",
            _ => unreachable!("all_packs lists the four renderer packs"),
        };
        assert!(
            css.contains(expected_breakpoint),
            "{id} responsive breakpoint"
        );
        assert!(
            css.contains(".docli-section-table tbody td::before"),
            "{id} scoped section labels"
        );
        assert!(
            css.contains("content:attr(data-label)"),
            "{id} uses each section's actual label"
        );
        assert!(
            css.contains("width:100%"),
            "{id} retains desktop table width"
        );
        assert!(css.contains("@media print"), "{id} print rules");
        assert!(
            css.contains(".docli-section-table { display:table; width:100%; }")
                || css.contains(".docli-section-table{display:table;width:100%}"),
            "{id} print table layout"
        );
        assert!(
            !css.contains("@media screen and (min-width:1280px)"),
            "{id} has no desktop override"
        );
    }
}

#[test]
fn identifier_columns_have_content_sizing_and_bounded_wrapping() {
    let model: CliModel = serde_json::from_str(SECTION_MODEL).unwrap();
    for (id, reference) in all_packs() {
        let pack = resolve_pack(&reference).unwrap();
        let html = render_pack(
            &pack,
            &model,
            &ThemeMap::new(),
            &docli::templates::RenderContext::default(),
        )
        .unwrap();
        assert!(
            html.contains("@media screen and (min-width:761px)"),
            "{id}: missing desktop-only column sizing"
        );
        if id == "cli-doc" {
            assert!(
                html.contains(".docli-section-table {table-layout:fixed}"),
                "{id}: section identifiers use the bounded section-table layout"
            );
        } else {
            assert!(
                html.contains(".docli-argument-table td:nth-child(-n+3), .docli-section-table td:first-child {width:1%}"),
                "{id}: identifier cells do not size to their content"
            );
        }
        assert!(
            html.contains("width:max-content; max-width:24ch; white-space:normal; overflow-wrap:normal; word-break:normal"),
            "{id}: missing 24ch identifier cap or token-preserving wrap"
        );
        if id != "cli-doc" {
            assert!(
                html.contains("max-width:clamp(9.3ch,calc(9.3ch + 25vw - 240px),24ch)"),
                "{id}: responsive identifier cap"
            );
            assert!(
                !html.contains("min-width:12rem"),
                "{id}: description floor can overflow its card"
            );
        }
        assert!(html.contains("function identifierCell(text)"), "{id}");
        assert!(html.contains("span.append(el(\"wbr\"))"), "{id}");
    }
}

#[test]
fn dense_argument_tables_are_scrollable_inside_their_cards() {
    let model: CliModel = serde_json::from_slice(
        &fs::read(repo_path("tests/fixtures/layout-synth4-model.json"))
            .expect("read synth4 argument layout fixture"),
    )
    .expect("parse synth4 argument layout fixture");

    for (id, reference) in [
        ("default", TemplateRef::bundled(BundledPackId::Default)),
        (
            "quarto-docs",
            TemplateRef::dir(repo_path("templates/html/quarto-docs")),
        ),
        (
            "fancytree-nav",
            TemplateRef::dir(repo_path("templates/html/fancytree-nav")),
        ),
    ] {
        let pack = resolve_pack(&reference).unwrap_or_else(|err| panic!("{id}: {err}"));
        let html = render_pack(
            &pack,
            &model,
            &ThemeMap::new(),
            &docli::templates::RenderContext::default(),
        )
        .unwrap_or_else(|err| panic!("{id}: {err}"));
        assert!(
            html.contains("table.className = \"docli-argument-table\""),
            "{id} argument-table renderer"
        );
        assert!(
            html.contains("v-with-very-long-key-and-equals-sign-beyond-cap"),
            "{id} dense value name"
        );
        assert!(html.contains("CONFIGURATION"), "{id} ordinary value name");
        assert!(
            html.contains(dense_argument_scroll::RULE),
            "{id} scroll rule"
        );
        assert!(
            html.contains("@media screen and (min-width:761px) and (max-width:1240px) {\n  .docli-argument-table td:nth-child(3) .docli-identifier {width:min-content; min-width:0; max-width:16ch}"),
            "{id} value names retain a readable minimum width"
        );
        let css = pack
            .style_template
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let scroll_rule = css
            .find(dense_argument_scroll::RULE)
            .unwrap_or_else(|| panic!("{id} dense argument card must contain horizontal overflow"));
        let first_media = css.find("@media screen").expect("screen media query");
        assert!(
            scroll_rule < first_media,
            "{id} argument card overflow must apply at desktop stress widths"
        );
    }
}

#[test]
fn cli_doc_options_use_stacked_wrappable_cards() {
    let model: CliModel = serde_json::from_slice(
        &fs::read(repo_path("tests/fixtures/layout-synth4-model.json"))
            .expect("read synth4 argument layout fixture"),
    )
    .expect("parse synth4 argument layout fixture");
    let pack = resolve_pack(&TemplateRef::dir(repo_path("templates/html/cli-doc")))
        .expect("resolve cli-doc pack");
    let html = render_pack(
        &pack,
        &model,
        &ThemeMap::new(),
        &docli::templates::RenderContext::default(),
    )
    .expect("render cli-doc pack");
    assert!(html.contains("option-card"));
    assert!(!html.contains("table.className = \"docli-argument-table\""));
    assert!(html.contains(".option-card{overflow-wrap:anywhere;"));
}
