#![cfg(feature = "render")]
#[path = "common/identifier_layout.rs"]
mod identifier_layout;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_docli"))
        .args(args)
        .output()
        .unwrap()
}
fn name(path: &Path) -> &str {
    path.to_str().unwrap()
}
fn write_model(path: &Path, name: &str) {
    fs::write(path, serde_json::to_vec(&json!({"name":name,"version":"1.2","description":"A description","usage":"command [OPTIONS]","subcommands":[{"name":"Run Once"},{"name":"run-once"}]})).unwrap()).unwrap();
}
fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn all_packs_write_static_index_and_show_hashes() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    write_model(&a, "Alpha");
    write_model(&b, "Beta");
    for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
        let dir = tmp.path().join(pack);
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("templates/html")
            .join(pack);
        let args = [
            "generate",
            "--input",
            name(&a),
            "--input",
            name(&b),
            "--html",
            name(&dir),
            "--template",
            name(&template),
            "--index-name",
            "start.html",
            "--index-title",
            "Tools",
            "--json",
        ];
        let result = run(&args);
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        let index = fs::read(dir.join("start.html")).unwrap();
        let text = std::str::from_utf8(&index).unwrap();
        assert!(
            text.contains("<h1>Tools</h1>")
                && text.contains("A description")
                && text.contains("command [OPTIONS]")
        );
        assert_eq!(value["data"]["index"]["sha256"], digest(&index));
        assert_eq!(value["data"]["outputs"][2]["kind"], "index");
        for (file, prefix) in [("alpha.html", "alpha"), ("beta.html", "beta")] {
            let page = fs::read_to_string(dir.join(file)).unwrap();
            assert!(text.contains(&format!("href=\"{file}\"")));
            for suffix in ["run-once", "run-once-2"] {
                let anchor = format!("{prefix}-{suffix}");
                assert!(text.contains(&format!("href=\"{file}#{anchor}\"")));
                assert!(page.contains(&format!("id=\"{anchor}\"")));
            }
        }
        let repeat = run(&args);
        assert!(repeat.status.success());
        assert_eq!(index, fs::read(dir.join("start.html")).unwrap());
        let show = run(&[
            "show",
            "--html",
            name(&dir),
            "--index-name",
            "start.html",
            "--json",
        ]);
        let value: Value = serde_json::from_slice(&show.stdout).unwrap();
        assert!(show.status.success());
        let reports = value["data"]["artifacts"].as_array().unwrap();
        assert_eq!(reports.len(), 3);
        assert_eq!(reports[0]["kind"], "index");
        for report in reports {
            let bytes = fs::read(report["path"].as_str().unwrap()).unwrap();
            assert_eq!(report["bytes"], bytes.len());
            assert_eq!(report["sha256"], digest(&bytes));
        }
        fs::remove_file(dir.join("beta.html")).unwrap();
        let show = run(&[
            "show",
            "--html",
            name(&dir),
            "--index-name",
            "start.html",
            "--json",
        ]);
        let value: Value = serde_json::from_slice(&show.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.OUTPUT_NOT_FOUND");
    }
}

#[test]
fn index_options_validate_before_writes_and_reservation_tracks_selected_name() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    write_model(&a, "index");
    write_model(&b, "Beta");
    let prefix = [
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
    ];
    let mut args = prefix.to_vec();
    args.extend(["--index-name", "../bad", "--json"]);
    let result = run(&args);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.USAGE");
    assert!(!out.exists());
    let mut args = prefix.to_vec();
    args.extend(["--index-name", "home.html", "--json"]);
    assert!(run(&args).status.success());
    assert!(out.join("home.html").exists() && out.join("index.html").exists());
    fs::remove_dir_all(&out).unwrap();
    let mut args = prefix.to_vec();
    args.extend(["--no-index", "--json"]);
    let result = run(&args);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(result.status.success());
    assert!(value["data"]["index"].is_null());
    assert!(out.join("index.html").exists());
    fs::remove_dir_all(&out).unwrap();
    write_model(&a, "Alpha");
    let mut args = prefix.to_vec();
    args.extend(["--no-index", "--json"]);
    assert!(run(&args).status.success());
    let result = run(&["show", "--html", name(&out), "--json"]);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.OUTPUT_NOT_FOUND");
    let single = tmp.path().join("single");
    for flag in [
        vec!["--no-index"],
        vec!["--index-name", "index.html"],
        vec!["--index-title", "Hello"],
    ] {
        let mut args = vec!["generate", "--input", name(&a), "--html", name(&single)];
        args.extend(flag);
        args.push("--json");
        let result = run(&args);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.USAGE");
        assert!(!single.exists());
    }
}

#[test]
fn optional_index_template_falls_back_and_invalid_template_is_rejected() {
    let tmp = tempfile::tempdir().unwrap();
    let pack = tmp.path().join("pack");
    fs::create_dir(&pack).unwrap();
    fs::write(pack.join("template.toml"), "id = \"custom\"\nname = \"Custom\"\nversion = \"1\"\ndescription = \"Custom\"\ntheme_schema = {}\n").unwrap();
    fs::write(pack.join("page.html.j2"), "<!doctype html>{{ tree }}").unwrap();
    fs::write(pack.join("style.css.j2"), "body {}\n").unwrap();
    fs::write(pack.join("script.js"), "").unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    write_model(&a, "Alpha");
    write_model(&b, "Beta");
    let out = tmp.path().join("out");
    let result = run(&[
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
        "--template",
        name(&pack),
        "--json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stdout)
    );
    assert!(fs::read_to_string(out.join("index.html"))
        .unwrap()
        .contains("docli-site"));
    fs::write(
        pack.join("index.html.j2"),
        "<script type='application/json' id = 'docli-site'>{{ site_json }}</script>",
    )
    .unwrap();
    let result = run(&[
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
        "--template",
        name(&pack),
        "--json",
    ]);
    assert!(result.status.success());
    let show = run(&["show", "--html", name(&out), "--json"]);
    let value: Value = serde_json::from_slice(&show.stdout).unwrap();
    assert_eq!(value["data"]["artifacts"].as_array().unwrap().len(), 3);
    fs::write(pack.join("index.html.j2"), "{{ unterminated").unwrap();
    let result = run(&["templates", "validate", name(&pack), "--json"]);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(value["error"]["code"], "DOCLI.TEMPLATE_INVALID");
}

#[test]
fn index_escapes_untrusted_model_text_and_embedded_json() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    fs::write(&a, serde_json::to_vec(&json!({"name":"Alpha","description":"</script><img src=x onerror=alert(1)>","usage":"<unsafe>"})).unwrap()).unwrap();
    write_model(&b, "Beta");
    let result = run(&[
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
        "--json",
    ]);
    assert!(result.status.success());
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    assert!(!html.contains("</script><img"));
    assert!(html.contains("&lt;img"));
    assert!(html.contains("\\u003c/script\\u003e"));
}

#[test]
fn single_input_matches_track_a_except_identifier_layout() {
    let tmp = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let input = root.join("fixtures/contract/model.json");
    for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
        let output = tmp.path().join(pack);
        let template = root.join("templates/html").join(pack);
        let result = run(&[
            "generate",
            "--input",
            name(&input),
            "--html",
            name(&output),
            "--template",
            name(&template),
            "--json",
        ]);
        assert!(result.status.success());
        let actual = fs::read(output.join("index.html")).unwrap();
        let track_a = fs::read(
            root.join("fixtures/join-single")
                .join(format!("{pack}.html")),
        )
        .unwrap();
        let normalized = identifier_layout::without_identifier_layout(
            std::str::from_utf8(&actual).unwrap(),
            pack != "cli-doc",
        );
        let mut expected = String::from_utf8(track_a).unwrap();
        for id in ["docli-data", "docli-search"] {
            let marker = format!("<script id=\"{id}\" type=\"application/json\">");
            let start = expected.find(&marker).expect("baseline JSON script") + marker.len();
            let end = start + expected[start..].find("</script>").unwrap();
            let value: Value = serde_json::from_str(&expected[start..end]).unwrap();
            let rendered_start =
                normalized.find(&marker).expect("generated JSON script") + marker.len();
            let rendered_end =
                rendered_start + normalized[rendered_start..].find("</script>").unwrap();
            assert_eq!(
                serde_json::from_str::<Value>(&normalized[rendered_start..rendered_end]).unwrap(),
                value
            );
            let payload = expected[start..end]
                .replace("<\\/", "</")
                .replace('<', "\\u003c")
                .replace('>', "\\u003e")
                .replace('&', "\\u0026")
                .replace('\u{2028}', "\\u2028")
                .replace('\u{2029}', "\\u2029");
            expected.replace_range(start..end, &payload);
        }
        assert_eq!(
            normalized, expected,
            "unexpected single-input change for {pack}"
        );
    }
}

#[test]
fn case_insensitive_and_windows_name_collisions_are_rejected_before_writes() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    write_model(&a, "Alpha");
    write_model(&b, "Beta");
    for index in ["Alpha.html", "CON", "nul.html", "Lpt1.txt", "bad?.html"] {
        let result = run(&[
            "generate",
            "--input",
            name(&a),
            "--input",
            name(&b),
            "--html",
            name(&out),
            "--index-name",
            index,
            "--json",
        ]);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.USAGE", "{index}");
        assert!(!out.exists());
    }
    for device in ["CON", "nul", "com1", "LPT9"] {
        write_model(&a, device);
        let result = run(&[
            "generate",
            "--input",
            name(&a),
            "--input",
            name(&b),
            "--html",
            name(&out),
            "--json",
        ]);
        let value: Value = serde_json::from_slice(&result.stdout).unwrap();
        assert_eq!(value["error"]["code"], "DOCLI.USAGE", "{device}");
        assert!(!out.exists());
    }
}

#[test]
fn show_ignores_script_markup_embedded_in_model_description() {
    let tmp = tempfile::tempdir().unwrap();
    let input = tmp.path().join("input.json");
    let out = tmp.path().join("out");
    fs::write(&input,serde_json::to_vec(&json!({"name":"Alpha","description":"Put <script id='docli-site'> in your index template"})).unwrap()).unwrap();
    let generated = run(&[
        "generate",
        "--input",
        name(&input),
        "--html",
        name(&out),
        "--json",
    ]);
    assert!(generated.status.success());
    let shown = run(&["show", "--html", name(&out), "--json"]);
    let value: Value = serde_json::from_slice(&shown.stdout).unwrap();
    assert!(shown.status.success(), "{value}");
    assert_eq!(value["data"]["artifacts"][0]["kind"], "html");
}

#[test]
fn reserved_dom_ids_remain_unique_on_every_pack() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    for (name, subs) in [("docli", vec!["data", "search"]), ("detail", vec!["run"])] {
        fs::write(&a, serde_json::to_vec(&json!({"name":name,"subcommands":subs.iter().map(|name|json!({"name":name})).collect::<Vec<_>>() })).unwrap()).unwrap();
        write_model(&b, "Other");
        for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
            let out = tmp.path().join(format!("{name}-{pack}"));
            let template = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("templates/html")
                .join(pack);
            let result = run(&[
                "generate",
                "--input",
                self::name(&a),
                "--input",
                self::name(&b),
                "--html",
                self::name(&out),
                "--template",
                self::name(&template),
                "--json",
            ]);
            assert!(result.status.success());
            let page = fs::read_to_string(out.join(format!("{name}.html"))).unwrap();
            for id in ["docli-data", "docli-search", "detail", "tree", "search"] {
                assert_eq!(
                    page.matches(&format!("id=\"{id}\"")).count(),
                    1,
                    "{name} {pack} {id}"
                );
            }
            if name == "docli" {
                assert!(
                    page.contains("id=\"docli-data-2\"") && page.contains("id=\"docli-search-2\"")
                );
            } else {
                assert!(page.contains("id=\"detail-2\""));
            }
        }
    }
}

#[test]
fn show_skips_comments_and_retains_documented_no_manifest_fallback() {
    let tmp = tempfile::tempdir().unwrap();
    let pack = tmp.path().join("pack");
    fs::create_dir(&pack).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("templates/html/default");
    for file in ["template.toml", "page.html.j2", "style.css.j2", "script.js"] {
        fs::copy(src.join(file), pack.join(file)).unwrap();
    }
    let template = fs::read_to_string(src.join("index.html.j2")).unwrap();
    let template = template.replace("<main", "<!-- add your own <script> tags below --><main");
    fs::write(pack.join("index.html.j2"), template).unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    let out = tmp.path().join("out");
    write_model(&a, "Alpha");
    write_model(&b, "Beta");
    let result = run(&[
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
        "--template",
        name(&pack),
        "--json",
    ]);
    assert!(result.status.success());
    let result = run(&["show", "--html", name(&out), "--json"]);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(result.status.success());
    assert_eq!(
        value["data"]["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["kind"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["index", "html", "html"]
    );
    fs::write(
        out.join("index.html"),
        "<!doctype html><h1>Standalone page</h1>",
    )
    .unwrap();
    let result = run(&["show", "--html", name(&out), "--json"]);
    let value: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(result.status.success());
    assert_eq!(value["data"]["artifacts"].as_array().unwrap().len(), 1);
    assert_eq!(value["data"]["artifacts"][0]["kind"], "html");
}

#[test]
fn multi_cli_layout_css_covers_index_and_switcher_in_every_pack() {
    let tmp = tempfile::tempdir().unwrap();
    let a = tmp.path().join("a.json");
    let b = tmp.path().join("b.json");
    write_model(&a, "Alpha");
    write_model(&b, "Beta");
    for pack in [
        "default",
        "cli-doc",
        "quarto-docs",
        "fancytree-nav",
        "_skeleton",
    ] {
        let dir = tmp.path().join(pack);
        let template = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("templates/html")
            .join(pack);
        let output = run(&[
            "generate",
            "--input",
            name(&a),
            "--input",
            name(&b),
            "--html",
            name(&dir),
            "--template",
            name(&template),
            "--cross-links",
            "--json",
        ]);
        assert!(
            output.status.success(),
            "{pack}: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        let index = fs::read_to_string(dir.join("index.html")).unwrap();
        let columns = if matches!(pack, "quarto-docs" | "fancytree-nav") {
            "var(--sidebar-w) minmax(0,1fr)"
        } else {
            "minmax(16rem,28%) minmax(0,1fr)"
        };
        assert!(
            index.contains(&format!(
                ".docli-site {{display:grid; grid-template-columns:{columns}"
            )),
            "{pack}: index grid does not match the pack sidebar"
        );
        let grid_rule = index
            .split(".docli-site {")
            .nth(1)
            .unwrap()
            .split('}')
            .next()
            .unwrap();
        assert!(
            !grid_rule.contains("max-width"),
            "{pack}: index grid is width-capped"
        );
        assert!(
            grid_rule.contains("padding:0"),
            "{pack}: grid padding changes column width"
        );
        assert!(
            index.contains(".docli-site-card {grid-column:2;"),
            "{pack}: cards not assigned to right column"
        );
        assert!(index.contains("@media (max-width:760px) {.docli-site {grid-template-columns:minmax(0,1fr)} .docli-site > h1, .docli-site-card {grid-column:1}"), "{pack}: no narrow layout");
        assert!(
            index.contains(".docli-site-subcommands {display:flex; flex-wrap:wrap;"),
            "{pack}: subcommand links cannot wrap"
        );
        for (file, other) in [("alpha.html", "beta.html"), ("beta.html", "alpha.html")] {
            let page = fs::read_to_string(dir.join(file)).unwrap();
            assert!(
                page.contains(".docli-clis {display:flex; flex-wrap:wrap;"),
                "{pack}: switcher cannot wrap"
            );
            assert!(
                page.contains(".docli-clis > * + * {border-left:"),
                "{pack}: missing separators"
            );
            assert!(
                page.contains(".docli-clis [aria-current=\"page\"] {font-weight:700;"),
                "{pack}: current page is not distinct"
            );
            assert!(
                page.contains("<nav class=\"docli-clis\""),
                "{pack}: missing switcher"
            );
            assert!(
                page.contains(&format!("href=\"{other}\"")),
                "{pack}: missing other page"
            );
        }
    }
}

#[test]
fn site_index_embeds_hostile_text_as_lossless_safe_json() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a.json");
    let b = temp.path().join("b.json");
    let hostile = "<>&\u{2028}\u{2029}</script><!--";
    fs::write(
        &a,
        serde_json::to_vec(&json!({"name":"Alpha", "description":hostile})).unwrap(),
    )
    .unwrap();
    write_model(&b, "Beta");
    let out = temp.path().join("out");
    let result = run(&[
        "generate",
        "--input",
        name(&a),
        "--input",
        name(&b),
        "--html",
        name(&out),
        "--json",
    ]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let html = fs::read_to_string(out.join("index.html")).unwrap();
    let marker = "<script id=\"docli-site\" type=\"application/json\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    let payload = &html[start..end];
    for raw in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
        assert!(!payload.contains(raw));
    }
    let site: Value = serde_json::from_str(payload).unwrap();
    assert_eq!(site["pages"][0]["description"], hostile);
}
