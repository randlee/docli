#![cfg(feature = "render")]

use docli::ops::{generate, GenerateRequest, InputSource};
use docli::templates::TemplateRef;
use docli::CliModel;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const PACKS: &[&str] = &["default", "cli-doc", "quarto-docs", "fancytree-nav"];
const ALPHA_NAME: &str = "<Alpha & CLI>";
const BETA_NAME: &str = "Beta \"Tool\"";

fn models() -> (CliModel, CliModel) {
    let alpha = json!({
        "name": ALPHA_NAME,
        "subcommands": [
            {"name":"Run Once"},
            {"name":"run-once"},
            {
                "name":"export",
                "see_also":[
                    {"cli":ALPHA_NAME,"command":["run-once"],"label":"same CLI collision"},
                    {"cli":BETA_NAME,"command":["run-once"],"label":"other CLI collision"},
                    {"cli":BETA_NAME,"label":"other CLI root"},
                    {"href":"https://example.test/guide","label":"External guide"}
                ]
            }
        ]
    });
    let beta = json!({
        "name": BETA_NAME,
        "subcommands": [
            {"name":"Run Once"},
            {"name":"run-once"},
            {
                "name":"import",
                "see_also":[
                    {"cli":ALPHA_NAME,"command":["run-once"],"label":"back to Alpha"}
                ]
            }
        ]
    });
    (
        serde_json::from_value(alpha).expect("Alpha model"),
        serde_json::from_value(beta).expect("Beta model"),
    )
}

fn write_models(dir: &Path) -> (PathBuf, PathBuf) {
    fs::create_dir_all(dir).expect("create input directory");
    let (alpha, beta) = models();
    let alpha_path = dir.join("alpha.json");
    let beta_path = dir.join("beta.json");
    fs::write(&alpha_path, serde_json::to_vec(&alpha).unwrap()).unwrap();
    fs::write(&beta_path, serde_json::to_vec(&beta).unwrap()).unwrap();
    (alpha_path, beta_path)
}

fn request(
    inputs: Vec<InputSource>,
    html_dir: PathBuf,
    pack: Option<&str>,
    cross_links: bool,
    no_index: bool,
    no_up_link: bool,
) -> GenerateRequest {
    let template = pack.map(|pack| {
        TemplateRef::dir(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("templates/html")
                .join(pack),
        )
    });
    {
        let mut request = GenerateRequest::new(inputs);
        request.html_dir = Some(html_dir);
        request.html_file = None;
        request.up_href = (!no_up_link).then(|| "https://docs.example.test/home".into());
        request.up_label = (!no_up_link).then(|| "Documentation home".into());
        request.no_up_link = no_up_link;
        request.preview = false;
        request.template = template;
        request.theme = None;
        request.markdown = None;
        request.index_name = None;
        request.index_title = None;
        request.no_index = no_index;
        request.cross_links = cross_links;
        request.error_catalogs = Vec::new();
        request.error_overlays = Vec::new();
        request.error_catalog_dir = None;
        request.schema_dir = None;
        request.schema_files = Vec::new();
        request.schema_membership = None;
        request.schema_history = Vec::new();
        request.schema_label = None;
        request.strict_links = true;
        request
    }
}

fn embedded_model(html: &str) -> Value {
    let marker = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(marker).expect("embedded model") + marker.len();
    let end = start + html[start..].find("</script>").expect("model end");
    serde_json::from_str(&html[start..end]).expect("embedded model JSON")
}

fn all_see_also_hrefs(value: &Value, output: &mut Vec<String>) {
    match value {
        Value::Object(object) => {
            if let Some(links) = object.get("see_also").and_then(Value::as_array) {
                output.extend(links.iter().filter_map(|link| {
                    link.get("resolved_href")
                        .and_then(Value::as_str)
                        .map(str::to_owned)
                }));
            }
            object
                .values()
                .for_each(|value| all_see_also_hrefs(value, output));
        }
        Value::Array(values) => values
            .iter()
            .for_each(|value| all_see_also_hrefs(value, output)),
        _ => {}
    }
}

fn href_values(fragment: &str) -> Vec<String> {
    fragment
        .split("href=\"")
        .skip(1)
        .filter_map(|tail| tail.split_once('"').map(|(href, _)| href.to_owned()))
        .collect()
}

fn switcher_markup(html: &str) -> Option<&str> {
    let start = html.find("<nav class=\"docli-clis\" aria-label=\"Other CLIs\">")?;
    let end = html[start..].find("</nav>")? + start + "</nav>".len();
    Some(&html[start..end])
}

fn assert_internal_target(root: &Path, from_file: &Path, href: &str) {
    if href.starts_with("http://") || href.starts_with("https://") || href.starts_with("mailto:") {
        return;
    }
    let (path_part, fragment) = href.split_once('#').unwrap_or((href, ""));
    let target = if path_part.is_empty() {
        from_file.to_path_buf()
    } else {
        from_file.parent().unwrap().join(path_part)
    };
    let target = if target.is_absolute() {
        target
    } else {
        root.join(target)
    };
    assert!(
        target.is_file(),
        "{href} from {} does not exist",
        from_file.display()
    );
    if !fragment.is_empty() {
        let html = fs::read_to_string(&target).expect("read linked page");
        assert!(
            html.contains(&format!("id=\"{fragment}\"")),
            "{href} has no target id"
        );
    }
}

fn assert_switcher(root: &Path, name: &str, pack: &str) {
    let page_path = root.join(format!("{name}.html"));
    let page = fs::read_to_string(&page_path).unwrap();
    let nav = switcher_markup(&page).unwrap_or_else(|| panic!("{pack}: missing switcher"));
    let (current_name, other_name, other_file) = if name == "alpha-cli" {
        (
            "&lt;Alpha &amp; CLI&gt;",
            "Beta &quot;Tool&quot;",
            "beta-tool.html",
        )
    } else {
        (
            "Beta &quot;Tool&quot;",
            "&lt;Alpha &amp; CLI&gt;",
            "alpha-cli.html",
        )
    };
    assert!(
        nav.contains(&format!(
            "<span aria-current=\"page\">{current_name}</span>"
        )),
        "{pack}: {nav}"
    );
    assert!(
        nav.contains(&format!("<a href=\"{other_file}\">{other_name}</a>")),
        "{pack}: {nav}"
    );
    let hrefs = href_values(nav);
    assert_eq!(hrefs, [other_file], "{pack}: {nav}");
    for href in hrefs {
        assert_internal_target(root, &page_path, &href);
    }
}

#[test]
fn phase_e_two_input_site_links_resolve() {
    let temp = tempfile::tempdir().unwrap();
    let (alpha_path, beta_path) = write_models(&temp.path().join("inputs"));
    for pack in PACKS {
        let out = temp.path().join(pack);
        let response = generate(request(
            vec![
                InputSource::File(alpha_path.clone()),
                InputSource::File(beta_path.clone()),
            ],
            out.clone(),
            Some(pack),
            true,
            false,
            false,
        ));
        assert!(response.ok, "{pack}: {:?}", response.error);
        let index_path = out.join("index.html");
        let index = fs::read_to_string(&index_path).unwrap();
        assert!(index.contains("Alpha &amp; CLI") && index.contains("Beta &quot;Tool&quot;"));
        let index_hrefs = href_values(&index);
        assert!(!index_hrefs.is_empty(), "{pack}: index has no links");
        for href in index_hrefs {
            assert_internal_target(&out, &index_path, &href);
        }

        for name in ["alpha-cli", "beta-tool"] {
            let page_path = out.join(format!("{name}.html"));
            let page = fs::read_to_string(&page_path).unwrap();
            assert_switcher(&out, name, pack);

            let projected = embedded_model(&page);
            let mut see_also = Vec::new();
            all_see_also_hrefs(&projected, &mut see_also);
            let expected = if name == "alpha-cli" {
                vec![
                    "#alpha-cli-run-once-2",
                    "beta-tool.html#beta-tool-run-once-2",
                    "beta-tool.html#beta-tool",
                    "https://example.test/guide",
                ]
            } else {
                vec!["alpha-cli.html#alpha-cli-run-once-2"]
            };
            assert_eq!(
                see_also, expected,
                "{pack} {name}: incorrect projected links"
            );
            for href in &see_also {
                assert_internal_target(&out, &page_path, href);
            }
        }
    }
}

#[test]
fn cross_links_switcher_flags_and_single_input_error() {
    let temp = tempfile::tempdir().unwrap();
    let (alpha_path, beta_path) = write_models(&temp.path().join("inputs"));
    for pack in PACKS {
        let inputs = vec![
            InputSource::File(alpha_path.clone()),
            InputSource::File(beta_path.clone()),
        ];

        let without_flag = temp.path().join(format!("{pack}-without-flag"));
        assert!(
            generate(request(
                inputs.clone(),
                without_flag.clone(),
                Some(pack),
                false,
                false,
                false
            ))
            .ok
        );
        for name in ["alpha-cli", "beta-tool"] {
            let html = fs::read_to_string(without_flag.join(format!("{name}.html"))).unwrap();
            assert!(
                switcher_markup(&html).is_none(),
                "{pack} emitted switcher without flag"
            );
        }

        let no_index = temp.path().join(format!("{pack}-no-index"));
        assert!(
            generate(request(
                inputs.clone(),
                no_index.clone(),
                Some(pack),
                true,
                true,
                false
            ))
            .ok
        );
        assert!(!no_index.join("index.html").exists());
        for name in ["alpha-cli", "beta-tool"] {
            assert_switcher(&no_index, name, pack);
        }

        let no_up = temp.path().join(format!("{pack}-no-up"));
        assert!(
            generate(request(
                inputs,
                no_up.clone(),
                Some(pack),
                true,
                false,
                true
            ))
            .ok
        );
        for name in ["alpha-cli", "beta-tool"] {
            assert_switcher(&no_up, name, pack);
            let html = fs::read_to_string(no_up.join(format!("{name}.html"))).unwrap();
            assert!(!html.contains("class=\"crumb\""), "{pack} kept up link");
        }

        let single_output = temp.path().join(format!("{pack}-single-input"));
        let response = generate(request(
            vec![InputSource::File(alpha_path.clone())],
            single_output.clone(),
            Some(pack),
            true,
            false,
            false,
        ));
        assert!(!response.ok, "{pack} accepted one input with --cross-links");
        assert_eq!(response.error.unwrap().code.as_str(), "DOCLI.USAGE");
        assert!(!single_output.exists());
    }
}

#[test]
fn cli_cross_links_flag_renders_switcher() {
    let temp = tempfile::tempdir().unwrap();
    let (alpha_path, beta_path) = write_models(&temp.path().join("inputs"));
    let output = temp.path().join("out");
    let result = Command::new(env!("CARGO_BIN_EXE_docli"))
        .args([
            "generate",
            "--input",
            alpha_path.to_str().unwrap(),
            "--input",
            beta_path.to_str().unwrap(),
            "--html",
            output.to_str().unwrap(),
            "--cross-links",
            "--no-index",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(!output.join("index.html").exists());
    assert!(switcher_markup(&fs::read_to_string(output.join("alpha-cli.html")).unwrap()).is_some());
}
