use std::io::Write;
use std::process::{Command, Stdio};

use crate::schema::CliModel;
use crate::search::{search_index, search_index_with_reserved};

fn models() -> Vec<CliModel> {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/js/parity-cases.json")).unwrap();
    serde_json::from_value(fixture["models"].clone()).unwrap()
}
fn run_vm(self_test: bool, reserve: bool) -> Vec<serde_json::Value> {
    let request = serde_json::json!({"models":models(),"selfTest":self_test,"reserve":reserve});
    run_vm_request(request)
}
fn run_vm_request(request: serde_json::Value) -> Vec<serde_json::Value> {
    let mut child = Command::new("node")
        .arg("tests/js/parity.js")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Node is required to test shipped JavaScript");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "Node harness failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn error_index_filters_hide_empty_class_and_crate_sections() {
    use crate::render::error_catalog::render_pages;
    use crate::schema::ErrorCodeSpec;

    let catalog: Vec<ErrorCodeSpec> = serde_json::from_value(serde_json::json!([
        {"code":"A.INPUT","meaning":"alpha input","crate":"alpha","class":"INPUT","module":"module-a"},
        {"code":"A.OUTPUT","meaning":"alpha output","crate":"alpha","class":"OUTPUT","module":"module-b"},
        {"code":"B.INPUT","meaning":"beta input","crate":"beta","class":"INPUT","module":"module-b"}
    ])).unwrap();
    let page = render_pages(&catalog).unwrap().remove(0);
    let script = page
        .html
        .rsplit_once("<script>")
        .unwrap()
        .1
        .strip_suffix("</script></body></html>")
        .unwrap();
    let request = serde_json::json!({"script": script, "groups": [
        {"id":"alpha", "classes":[
            {"id":"alpha-input", "rows":[{"id":"alpha-input-row", "dataset":{"module":"module-a", "search":"alpha input"}}]},
            {"id":"alpha-output", "rows":[{"id":"alpha-output-row", "dataset":{"module":"module-b", "search":"alpha output"}}]}
        ]},
        {"id":"beta", "classes":[
            {"id":"beta-input", "rows":[{"id":"beta-input-row", "dataset":{"module":"module-b", "search":"beta input"}}]}
        ]}
    ]});
    let mut child = Command::new("node")
        .arg("tests/js/error-index-dom.js")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Node is required to test shipped JavaScript");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())
        .unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success(),
        "Node harness failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    let states: Vec<serde_json::Value> = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(states[0]["visibleRows"].as_array().unwrap().len(), 3);
    assert_eq!(
        states[1]["visibleRows"],
        serde_json::json!(["alpha-input-row"])
    );
    assert_eq!(
        states[1]["visibleClasses"],
        serde_json::json!(["alpha-input"])
    );
    assert_eq!(states[1]["visibleCrates"], serde_json::json!(["alpha"]));
    assert_eq!(
        states[2]["visibleRows"],
        serde_json::json!(["beta-input-row"])
    );
    assert_eq!(
        states[2]["visibleClasses"],
        serde_json::json!(["beta-input"])
    );
    assert_eq!(states[2]["visibleCrates"], serde_json::json!(["beta"]));
    assert_eq!(states[3]["visibleRows"], serde_json::json!([]));
    assert_eq!(states[3]["visibleClasses"], serde_json::json!([]));
    assert_eq!(states[3]["visibleCrates"], serde_json::json!([]));
    assert_eq!(states[3]["noMatches"], true);
    assert_eq!(states[4]["visibleRows"].as_array().unwrap().len(), 3);
    assert_eq!(states[4]["noMatches"], false);
}

#[test]
fn javascript_sections_render() {
    fn assert_cell(section: &serde_json::Value, label: &str, value: impl ToString) {
        let expected = serde_json::json!({"label": label, "text": value.to_string()});
        assert!(section["cells"].as_array().unwrap().contains(&expected));
    }

    fn assert_rendered(output: &[serde_json::Value], cases: &[CliModel]) {
        assert_eq!(output.len(), cases.len() * 4);
        for result in output {
            let model_index = result["modelIndex"].as_u64().unwrap() as usize;
            let model = &cases[model_index];
            let sections = result["sections"].as_array().expect("section panels");
            for (key, title, has_rows) in [
                (
                    "environment",
                    "Environment",
                    !model.sections.environment.is_empty(),
                ),
                (
                    "exit_codes",
                    "Exit codes",
                    !model.sections.exit_codes.is_empty(),
                ),
                (
                    "error_codes",
                    "Error codes",
                    !model.sections.error_codes.is_empty(),
                ),
            ] {
                let section = sections.iter().find(|section| section["section"] == key);
                assert_eq!(section.is_some(), has_rows, "{}: {key}", result["path"]);
                if let Some(section) = section {
                    assert!(section["aria"].as_array().unwrap().contains(&title.into()));
                    match key {
                        "environment" => {
                            for row in &model.sections.environment {
                                assert_cell(section, "Name", &row.name);
                                assert_cell(section, "Description", &row.description);
                                assert_cell(section, "Option", row.option.as_deref().unwrap_or(""));
                            }
                        }
                        "exit_codes" => {
                            for row in &model.sections.exit_codes {
                                assert_cell(section, "Code", row.code);
                                assert_cell(section, "Meaning", &row.meaning);
                            }
                        }
                        "error_codes" => {
                            for row in &model.sections.error_codes {
                                assert_cell(section, "Code", &row.code);
                                assert_cell(section, "Meaning", &row.meaning);
                                assert_cell(
                                    section,
                                    "Exit code",
                                    row.exit_code
                                        .map_or_else(String::new, |value| value.to_string()),
                                );
                            }
                        }
                        _ => unreachable!(),
                    }
                }
            }
        }
    }

    let cases = models();
    let output = run_vm(false, true);
    assert_rendered(&output, &cases);
    let single_paths = [
        "templates/html/default/single-script.js",
        "templates/html/cli-doc/single-script.js",
        "templates/html/quarto-docs/single-script.js",
        "templates/html/fancytree-nav/docli-app.js",
    ];
    let single_output = run_vm_request(serde_json::json!({
        "models": cases,
        "reserve": false,
        "paths": single_paths
    }));
    assert_rendered(&single_output, &models());
}

#[test]
fn javascript_see_also_panel() {
    use crate::ops::{generate, GenerateRequest, InputSource};
    let temp = tempfile::tempdir().unwrap();
    let input = temp.path().join("model.json");
    let output = temp.path().join("html");
    let json = r##"{"name":"demo","sections":{"environment":[{"name":"DEMO_CONFIG"}],"exit_codes":[{"code":7,"meaning":"partial"}],"error_codes":[{"code":"DEMO.FAIL","meaning":"failure","exit_code":2}]},"subcommands":[{"name":"run"}],"see_also":[{"cli":"demo","command":["run"]},{"cli":"demo"},{"href":"https://example.test/guide","label":"</script><img src=x onerror=alert(1)>"},{"cli":"other","command":["install"]},{"href":"https://example.test/no-label"}]}"##;
    std::fs::write(&input, json).unwrap();
    let generated = generate(GenerateRequest {
        strict_links: false,
        html_file: None,
        up_href: None,
        up_label: None,
        no_up_link: false,
        inputs: vec![InputSource::File(input)],
        html_dir: Some(output.clone()),
        preview: false,
        template: None,
        theme: None,
        markdown: None,
        index_name: None,
        index_title: None,
        no_index: false,
        cross_links: false,
        error_catalogs: Vec::new(),
        error_overlays: Vec::new(),
        error_catalog_dir: None,
        schema_dir: None,
        schema_files: Vec::new(),
        schema_membership: None,
        schema_history: Vec::new(),
        schema_label: None,
    });
    assert!(generated.ok);
    let html = std::fs::read_to_string(output.join("index.html")).unwrap();
    let opening = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(opening).unwrap() + opening.len();
    let end = start + html[start..].find("</script>").unwrap();
    let embedded_source = &html[start..end];
    assert!(!embedded_source.contains("</script>"));
    assert!(embedded_source.contains("\\u003c/script\\u003e"));
    let projected: serde_json::Value = serde_json::from_str(&html[start..end]).unwrap();
    assert_eq!(
        projected["see_also"][2]["label"],
        "</script><img src=x onerror=alert(1)>"
    );
    assert_eq!(
        projected["see_also"][0]["command"],
        serde_json::json!(["run"])
    );
    assert_eq!(projected["see_also"][0]["resolved_href"], "#demo-run");
    let rendered = run_vm_request(serde_json::json!({
        "models": [projected.clone()],
        "reserve": false,
        "targetHash": "#demo"
    }));
    let single_paths = [
        "templates/html/default/single-script.js",
        "templates/html/cli-doc/single-script.js",
        "templates/html/quarto-docs/single-script.js",
        "templates/html/fancytree-nav/docli-app.js",
    ];
    let single_rendered = run_vm_request(serde_json::json!({
        "models": [projected],
        "reserve": false,
        "targetHash": "#demo",
        "paths": single_paths
    }));
    assert_eq!(rendered.len(), 4);
    assert_eq!(single_rendered.len(), 4);
    for result in rendered.into_iter().chain(single_rendered) {
        assert_eq!(result["hashes"], serde_json::json!(["#demo"]));
        let sections = result["sections"].as_array().unwrap();
        let order: Vec<_> = sections
            .iter()
            .map(|section| section["section"].as_str().unwrap())
            .collect();
        assert_eq!(
            order,
            ["environment", "exit_codes", "error_codes", "see_also"]
        );
        assert_eq!(
            result["seeAlso"],
            serde_json::json!([
                {"text":"demo run", "href":"#demo-run"},
                {"text":"demo", "href":"#demo"},
                {"text":"</script><img src=x onerror=alert(1)>", "href":"https://example.test/guide"},
                {"text":"other install", "href":null},
                {"text":"https://example.test/no-label", "href":"https://example.test/no-label"}
            ]),
            "{}",
            result["path"]
        );
    }
    assert_cross_links();
}

fn assert_cross_links() {
    use crate::ops::{generate, GenerateRequest, InputSource};
    use crate::templates::TemplateRef;
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    let b = temp.path().join("b.json");
    let alpha: CliModel=serde_json::from_str(r#"{"name":"Alpha","subcommands":[{"name":"export","see_also":[{"cli":"Beta Tool","command":["run-once"]},{"cli":"Beta Tool"}]}]}"#).unwrap();
    let beta: CliModel = serde_json::from_str(
        r#"{"name":"Beta Tool","subcommands":[{"name":"Run Once"},{"name":"run-once"}]}"#,
    )
    .unwrap();
    std::fs::write(&a, serde_json::to_vec(&alpha).unwrap()).unwrap();
    std::fs::write(&b, serde_json::to_vec(&beta).unwrap()).unwrap();
    let anchors = crate::search::command_anchors_by_path(&beta, true);
    let filename = format!("{}.html", crate::search::slug(&beta.name));
    let expected = format!(
        "{filename}#{}",
        anchors[&vec![beta.name.clone(), "run-once".into()]]
    );
    let root_href = format!("{filename}#{}", anchors[&vec![beta.name.clone()]]);
    for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
        let out = temp.path().join(pack);
        let template = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("templates/html")
            .join(pack);
        let result = generate(GenerateRequest {
            strict_links: true,
            inputs: vec![InputSource::File(a.clone()), InputSource::File(b.clone())],
            html_dir: Some(out.clone()),
            html_file: None,
            up_href: None,
            up_label: None,
            no_up_link: false,
            preview: false,
            template: Some(TemplateRef::dir(template)),
            theme: None,
            markdown: None,
            index_name: None,
            index_title: None,
            no_index: false,
            cross_links: false,
            error_catalogs: Vec::new(),
            error_overlays: Vec::new(),
            error_catalog_dir: None,
            schema_dir: None,
            schema_files: Vec::new(),
            schema_membership: None,
            schema_history: Vec::new(),
            schema_label: None,
        });
        assert!(result.ok, "{pack}");
        let html = std::fs::read_to_string(out.join("alpha.html")).unwrap();
        let marker = "<script id=\"docli-data\" type=\"application/json\">";
        let start = html.find(marker).unwrap() + marker.len();
        let end = start + html[start..].find("</script>").unwrap();
        let value: serde_json::Value = serde_json::from_str(&html[start..end]).unwrap();
        assert_eq!(
            value["subcommands"][0]["see_also"][0]["resolved_href"],
            expected
        );
        assert_eq!(
            value["subcommands"][0]["see_also"][1]["resolved_href"],
            root_href
        );
        let target = std::fs::read_to_string(out.join(&filename)).unwrap();
        assert!(target.contains(&format!(
            "id=\"{}\"",
            anchors[&vec![beta.name.clone(), "run-once".into()]]
        )));
        let rendered = run_vm_request(
            serde_json::json!({"models":[value],"reserve":true,"targetHash":"#alpha-export"}),
        );
        assert_eq!(rendered.len(), 4);
        for page in rendered {
            assert_eq!(page["seeAlso"][0]["href"], expected);
            assert_eq!(page["seeAlso"][1]["href"], root_href);
        }
    }
}

#[test]
fn cross_links_match_search_helpers() {
    assert_cross_links();
}

#[test]
fn javascript_anchor_parity() {
    assert_cross_cli_fixture_parity();
    let output = run_vm(false, true);
    let models = models();
    assert_eq!(output.len(), models.len() * 4);
    for (i, model) in models.iter().enumerate() {
        let expected: Vec<_> = search_index_with_reserved(model, true)
            .into_iter()
            .map(|entry| entry.anchor)
            .collect();
        // Compare actual static index hrefs against the same authoritative anchors
        // that drive each script's observable location.hash.
        if !crate::search::slug(&model.name).is_empty() {
            use crate::ops::{generate, GenerateRequest, InputSource};
            let temp = tempfile::tempdir().unwrap();
            let first = temp.path().join("first.json");
            let second = temp.path().join("second.json");
            std::fs::write(&first, serde_json::to_vec(model).unwrap()).unwrap();
            std::fs::write(&second, br#"{"name":"other-fixture"}"#).unwrap();
            let out = temp.path().join("out");
            let result = generate(GenerateRequest {
                strict_links: false,
                html_file: None,
                up_href: None,
                up_label: None,
                no_up_link: false,
                inputs: vec![InputSource::File(first), InputSource::File(second)],
                html_dir: Some(out.clone()),
                preview: false,
                template: None,
                theme: None,
                markdown: None,
                index_name: None,
                index_title: None,
                no_index: false,
                cross_links: false,
                error_catalogs: Vec::new(),
                error_overlays: Vec::new(),
                error_catalog_dir: None,
                schema_dir: None,
                schema_files: Vec::new(),
                schema_membership: None,
                schema_history: Vec::new(),
                schema_label: None,
            });
            assert!(result.ok);
            let index = std::fs::read_to_string(out.join("index.html")).unwrap();
            let file = format!("{}.html", crate::search::slug(&model.name));
            let mut offset = 1;
            for child in &model.subcommands {
                assert!(index.contains(&format!("href=\"{file}#{}\"", expected[offset])));
                offset += search_index(child).len();
            }
        }
        for result in &output[i * 4..i * 4 + 4] {
            let actual: Vec<String> = serde_json::from_value(result["anchors"].clone()).unwrap();
            assert_eq!(actual, expected, "{}", result["path"]);
            let hashes: Vec<String> = serde_json::from_value(result["hashes"].clone()).unwrap();
            assert_eq!(hashes.len(), expected.len());
            for (hash, anchor) in hashes.iter().zip(&expected) {
                assert_eq!(
                    hash.strip_prefix('#').unwrap_or(hash),
                    anchor,
                    "{}",
                    result["path"]
                );
            }
        }
    }
}
#[test]
fn javascript_anchor_parity_without_reservation() {
    let output = run_vm(false, false);
    for (i, model) in models().iter().enumerate() {
        let expected: Vec<_> = search_index(model)
            .into_iter()
            .map(|entry| entry.anchor)
            .collect();
        for result in &output[i * 4..i * 4 + 4] {
            let actual: Vec<String> = serde_json::from_value(result["anchors"].clone()).unwrap();
            let hashes: Vec<String> = serde_json::from_value(result["hashes"].clone()).unwrap();
            assert_eq!(actual, expected, "{}", result["path"]);
            for (hash, anchor) in hashes.iter().zip(&expected) {
                assert_eq!(
                    hash.strip_prefix('#').unwrap_or(hash),
                    anchor,
                    "{}",
                    result["path"]
                );
            }
        }
    }
}
#[test]
fn fancytree_script_ends_with_app() {
    let bundled = include_str!("../templates/html/fancytree-nav/script.js");
    let app = include_str!("../templates/html/fancytree-nav/docli-app.js");
    assert!(bundled.ends_with(app));
}
#[test]
fn dom_stub_surface_self_test() {
    assert!(
        !include_str!("../tests/js/parity.js").contains("timeout:"),
        "VM checks must not use wall-clock timeouts"
    );
    assert_eq!(run_vm(true, true).len(), models().len() * 4);
}

#[test]
fn index_anchors_match_search_helpers() {
    use crate::ops::{generate, GenerateRequest, InputSource};
    let temp = tempfile::tempdir().unwrap();
    let models: Vec<CliModel> = models().into_iter().take(2).collect();
    let names = ["CLI One", "TéST! Two"];
    let mut inputs = Vec::new();
    for (i, model) in models.iter().enumerate() {
        let mut model = model.clone();
        model.name = names[i].into();
        let file = temp.path().join(format!("{i}.json"));
        std::fs::write(&file, serde_json::to_vec(&model).unwrap()).unwrap();
        inputs.push(InputSource::File(file));
    }
    let out = temp.path().join("out");
    let response = generate(GenerateRequest {
        strict_links: false,
        html_file: None,
        up_href: None,
        up_label: None,
        no_up_link: false,
        inputs,
        html_dir: Some(out.clone()),
        preview: false,
        template: None,
        theme: None,
        markdown: None,
        index_name: None,
        index_title: None,
        no_index: false,
        cross_links: false,
        error_catalogs: Vec::new(),
        error_overlays: Vec::new(),
        error_catalog_dir: None,
        schema_dir: None,
        schema_files: Vec::new(),
        schema_membership: None,
        schema_history: Vec::new(),
        schema_label: None,
    });
    let data = response.data.unwrap();
    let index = std::fs::read_to_string(out.join("index.html")).unwrap();
    for (i, model) in models.iter().enumerate() {
        let mut model = model.clone();
        model.name = names[i].into();
        let file = format!("{}.html", crate::search::slug(&model.name));
        // ops::generate_inner calls search::slug; index links consume the resulting filename.
        assert_eq!(data.pages.as_ref().unwrap()[i].path, out.join(&file));
        assert!(index.contains(&format!("href=\"{file}\"")));
        let page = std::fs::read_to_string(out.join(&file)).unwrap();
        let expected = search_index_with_reserved(&model, true);
        for entry in &expected {
            assert!(page.contains(&format!("id=\"{}\"", entry.anchor)));
        }
        let mut offset = 1;
        for child in &model.subcommands {
            let anchor = &expected[offset].anchor;
            assert!(index.contains(&format!("href=\"{file}#{anchor}\"")));
            offset += search_index(child).len();
        }
    }
}

#[test]
fn reserved_anchors_cover_pack_owned_template_ids() {
    let packs = [
        include_str!("../templates/html/default/page.html.j2"),
        include_str!("../templates/html/cli-doc/page.html.j2"),
        include_str!("../templates/html/quarto-docs/page.html.j2"),
        include_str!("../templates/html/fancytree-nav/page.html.j2"),
    ];
    for template in packs {
        for part in template.split("id=\"").skip(1) {
            let id = part.split('"').next().unwrap();
            assert!(
                crate::search::RESERVED_ANCHORS.contains(&id),
                "pack-owned id {id} must be reserved"
            );
        }
    }
    for id in ["docli-status", "docli-search-status"] {
        assert!(crate::search::RESERVED_ANCHORS.contains(&id));
    }
}

#[test]
fn pack_without_single_script_routes_reserved_names_in_both_modes() {
    use crate::ops::{generate, GenerateRequest, InputSource};
    use crate::templates::TemplateRef;
    let temp = tempfile::tempdir().unwrap();
    let pack = temp.path().join("pack");
    std::fs::create_dir(&pack).unwrap();
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/html/default");
    for file in [
        "template.toml",
        "page.html.j2",
        "style.css.j2",
        "script.js",
        "index.html.j2",
    ] {
        std::fs::copy(source.join(file), pack.join(file)).unwrap();
    }
    let input = temp.path().join("model.json");
    let second = temp.path().join("other.json");
    std::fs::write(
        &input,
        br#"{"name":"docli","subcommands":[{"name":"data","description":"sub data"}]}"#,
    )
    .unwrap();
    std::fs::write(&second, br#"{"name":"other"}"#).unwrap();
    for multi in [false, true] {
        let out = temp.path().join(if multi { "multi" } else { "single" });
        let mut inputs = vec![InputSource::File(input.clone())];
        if multi {
            inputs.push(InputSource::File(second.clone()));
        }
        let result = generate(GenerateRequest {
            strict_links: false,
            html_file: None,
            up_href: None,
            up_label: None,
            no_up_link: false,
            inputs,
            html_dir: Some(out.clone()),
            preview: false,
            template: Some(TemplateRef::dir(&pack)),
            theme: None,
            markdown: None,
            index_name: None,
            index_title: None,
            no_index: false,
            cross_links: false,
            error_catalogs: Vec::new(),
            error_overlays: Vec::new(),
            error_catalog_dir: None,
            schema_dir: None,
            schema_files: Vec::new(),
            schema_membership: None,
            schema_history: Vec::new(),
            schema_label: None,
        });
        assert!(result.ok);
        let page =
            std::fs::read_to_string(out.join(if multi { "docli.html" } else { "index.html" }))
                .unwrap();
        let anchor = if multi { "docli-data-2" } else { "docli-data" };
        let request = serde_json::json!({"html":page,"hash":anchor});
        let mut child = Command::new("node")
            .arg("tests/js/rendered-page.js")
            .current_dir(env!("CARGO_MANIFEST_DIR"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("Node required");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(request.to_string().as_bytes())
            .unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(value["hash"], format!("#{anchor}"));
        assert_eq!(value["anchors"][1], anchor);
        assert!(
            value["detail"].as_str().unwrap().contains("sub data"),
            "{value}"
        );
    }
}

fn assert_cross_cli_fixture_parity() {
    use crate::ops::{generate, GenerateRequest, InputSource};
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("../tests/js/parity-cases.json")).unwrap();
    let all = models();
    let chosen: Vec<_> = all
        .iter()
        .filter(|model| ["Demo", "docli", "detail"].contains(&model.name.as_str()))
        .collect();
    let temp = tempfile::tempdir().unwrap();
    let inputs: Vec<_> = chosen
        .iter()
        .enumerate()
        .map(|(i, model)| {
            let path = temp.path().join(format!("{i}.json"));
            std::fs::write(&path, serde_json::to_vec(model).unwrap()).unwrap();
            InputSource::File(path)
        })
        .collect();
    let out = temp.path().join("out");
    let result = generate(GenerateRequest {
        strict_links: true,
        inputs,
        html_dir: Some(out.clone()),
        html_file: None,
        up_href: None,
        up_label: None,
        no_up_link: false,
        preview: false,
        template: None,
        theme: None,
        markdown: None,
        index_name: None,
        index_title: None,
        no_index: false,
        cross_links: false,
        error_catalogs: Vec::new(),
        error_overlays: Vec::new(),
        error_catalog_dir: None,
        schema_dir: None,
        schema_files: Vec::new(),
        schema_membership: None,
        schema_history: Vec::new(),
        schema_label: None,
    });
    assert!(result.ok);
    let html = std::fs::read_to_string(out.join("demo.html")).unwrap();
    let marker = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    let projected: serde_json::Value = serde_json::from_str(&html[start..end]).unwrap();
    let rendered = run_vm_request(
        serde_json::json!({"models":[projected.clone()],"reserve":true,"targetHash":"#demo"}),
    );
    assert_eq!(rendered.len(), 4);
    for expected in fixture["cross_links"].as_array().unwrap() {
        let index = expected["index"].as_u64().unwrap() as usize;
        assert_eq!(projected["name"], expected["source"]);
        assert_eq!(projected["see_also"][index]["cli"], expected["target"]);
        let target = chosen
            .iter()
            .find(|model| model.name == expected["target"].as_str().unwrap())
            .unwrap();
        let mut command = vec![target.name.clone()];
        command.extend(
            expected["command"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_owned()),
        );
        let anchors = crate::search::command_anchors_by_path(target, true);
        let href = format!(
            "{}.html#{}",
            crate::search::slug(&target.name),
            anchors[&command]
        );
        assert_eq!(href, expected["href"]);
        let target_html = std::fs::read_to_string(
            out.join(format!("{}.html", crate::search::slug(&target.name))),
        )
        .unwrap();
        assert!(target_html.contains(&format!("id=\"{}\"", anchors[&command])));
        assert_eq!(projected["see_also"][index]["resolved_href"], href);
        for result in &rendered {
            assert_eq!(result["seeAlso"][index]["href"], href, "{}", result["path"]);
        }
    }
}

#[test]
fn identifier_breaks_only_at_dash_equals_and_pipe_in_all_packs() {
    let model = serde_json::json!({"name":"demo", "sections":{"environment":[{"name":"a-b=c_d|e","description":"example"}]}});
    let output = run_vm_request(serde_json::json!({"models":[model]}));
    assert_eq!(output.len(), 4);
    for result in output {
        let identifiers = result["identifiers"].as_array().unwrap();
        let cell = identifiers
            .iter()
            .find(|v| v["text"] == "a-b=c_d|e")
            .unwrap_or_else(|| panic!("missing section identifier in {}", result["path"]));
        assert_eq!(
            cell["parts"],
            serde_json::json!([
                {"tag":"span","text":"a-"}, {"tag":"wbr","text":""},
                {"tag":"span","text":"b="}, {"tag":"wbr","text":""},
                {"tag":"span","text":"c_d|"}, {"tag":"wbr","text":""},
            {"tag":"span","text":"e"}
            ]),
            "{}",
            result["path"]
        );
    }
}

#[test]
fn argument_values_and_choices_use_pipe_breakpoints() {
    let model = serde_json::json!({
        "name":"demo", "options":[{"name":"opt", "long":"--opt", "value_name":"ONE|TWO", "choices":["red|blue"]}]
    });
    let output = run_vm_request(serde_json::json!({"models":[model]}));
    for result in output {
        if result["path"].as_str().unwrap().contains("cli-doc/") {
            continue; // This pack renders arguments as cards, not a table.
        }
        let identifiers = result["identifiers"].as_array().unwrap();
        for (text, left, right) in [("ONE|TWO", "ONE|", "TWO"), ("red|blue", "red|", "blue")] {
            let item = identifiers
                .iter()
                .find(|item| item["text"] == text)
                .unwrap_or_else(|| panic!("missing {text} identifier in {}", result["path"]));
            assert_eq!(
                item["parts"],
                serde_json::json!([
                    {"tag":"span","text":left}, {"tag":"wbr","text":""}, {"tag":"span","text":right}
                ]),
                "{}",
                result["path"]
            );
        }
    }
}

#[test]
fn choices_are_distinct_wrappable_items() {
    let choices = [
        "json",
        "text",
        "yaml",
        "pretty-print",
        "html",
        "csv",
        "xml",
        "raw-data",
    ];
    let model = serde_json::json!({"name":"demo", "options":[{"name":"format", "long":"--format", "choices":choices}]});
    let output = run_vm_request(serde_json::json!({"models":[model]}));
    for result in output {
        if result["path"].as_str().unwrap().contains("cli-doc/") {
            continue;
        }
        let cells = result["choices"].as_array().unwrap();
        let cell = cells
            .iter()
            .find(|cell| cell["text"] == choices.join(", "))
            .unwrap_or_else(|| panic!("missing choices in {}", result["path"]));
        let parts = cell["parts"].as_array().unwrap();
        assert_eq!(parts.len(), choices.len() * 2 - 1);
        for (index, choice) in choices.iter().enumerate() {
            assert_eq!(
                parts[index * 2],
                serde_json::json!({"className":"docli-identifier", "text":choice})
            );
            if index > 0 {
                assert_eq!(
                    parts[index * 2 - 1],
                    serde_json::json!({"className":"", "text":", "})
                );
            }
        }
    }
}
