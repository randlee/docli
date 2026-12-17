use std::io::Write;
use std::process::{Command, Stdio};

use crate::schema::CliModel;
use crate::search::{search_index, search_index_with_reserved};

fn models() -> Vec<CliModel> {
    serde_json::from_str(include_str!("../tests/js/parity-cases.json")).unwrap()
}
fn run_vm(self_test: bool) -> Vec<serde_json::Value> {
    let models = models();
    let request = serde_json::json!({"models":models,"selfTest":self_test});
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
fn javascript_anchor_parity() {
    let output = run_vm(false);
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
                inputs: vec![InputSource::File(first), InputSource::File(second)],
                html_dir: Some(out.clone()),
                preview: false,
                template: None,
                theme: None,
                markdown: None,
                index_name: None,
                index_title: None,
                no_index: false,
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
    assert_eq!(run_vm(true).len(), models().len() * 4);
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
        inputs,
        html_dir: Some(out.clone()),
        preview: false,
        template: None,
        theme: None,
        markdown: None,
        index_name: None,
        index_title: None,
        no_index: false,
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
