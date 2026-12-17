#![cfg(feature = "render")]
use docli::ops::{generate, show, GenerateRequest, InputSource, ShowRequest};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};
fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}
fn run(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_docli"))
        .current_dir(cwd)
        .args(args)
        .output()
        .unwrap()
}
fn model(p: &Path, name: &str) {
    fs::write(
        p,
        serde_json::to_vec(&json!({"name":name,"subcommands":[{"name":"run"}]})).unwrap(),
    )
    .unwrap();
}
fn hash(b: &[u8]) -> String {
    format!("{:x}", Sha256::digest(b))
}
fn data(result: &std::process::Output) -> Value {
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn exact_file_and_show_report_real_hashes_and_parent() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("a.json");
    model(&a, "alpha");
    let result = run(
        t.path(),
        &[
            "generate",
            "--input",
            path(&a),
            "--html-file",
            "a.html",
            "--json",
        ],
    );
    assert!(result.status.success());
    let v = data(&result);
    let bytes = fs::read(t.path().join("a.html")).unwrap();
    assert_eq!(v["data"]["html_dir"], ".");
    assert_eq!(
        v["data"]["outputs"][0],
        json!({"kind":"html","path":"a.html","bytes":bytes.len(),"sha256":hash(&bytes)})
    );
    let shown = run(t.path(), &["show", "--html-file", "a.html", "--json"]);
    assert!(shown.status.success());
    assert_eq!(
        data(&shown)["data"]["artifacts"][0],
        v["data"]["outputs"][0]
    );
    let nested = run(
        t.path(),
        &[
            "generate",
            "--input",
            path(&a),
            "--html-file",
            "out/nested.html",
            "--json",
        ],
    );
    assert!(nested.status.success());
    assert_eq!(fs::read(t.path().join("out/nested.html")).unwrap(), bytes);
    let dir = run(
        t.path(),
        &["generate", "--input", path(&a), "--html", "dir", "--json"],
    );
    assert!(dir.status.success());
    assert_eq!(fs::read(t.path().join("dir/index.html")).unwrap(), bytes);
    fs::write(t.path().join("manual.md"), "manual").unwrap();
    let shown = run(
        t.path(),
        &[
            "show",
            "--html-file",
            "a.html",
            "--markdown",
            "manual.md",
            "--json",
        ],
    );
    assert!(shown.status.success());
    assert_eq!(
        data(&shown)["data"]["artifacts"].as_array().unwrap().len(),
        2
    );
    let missing = run(t.path(), &["show", "--html-file", "missing.html", "--json"]);
    assert_eq!(data(&missing)["error"]["code"], "DOCLI.OUTPUT_NOT_FOUND");
}

#[test]
fn invalid_combinations_and_unsafe_urls_fail_before_writes() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("a.json");
    let b = t.path().join("b.json");
    model(&a, "alpha");
    model(&b, "beta");
    let cases: Vec<Vec<&str>> = vec![
        vec!["--html-file", "out/a.html", "--html", "dir"],
        vec!["--html-file", "out/a.html", "--preview"],
        vec!["--html-file", "out/a.html", "--input", path(&b)],
        vec![
            "--html-file",
            "out/a.html",
            "--no-up-link",
            "--up-href",
            "../",
        ],
        vec![
            "--html-file",
            "out/a.html",
            "--no-up-link",
            "--up-label",
            "Home",
        ],
        vec![
            "--html-file",
            "out/a.html",
            "--up-href",
            "javascript:alert(1)",
        ],
        vec![
            "--html-file",
            "out/a.html",
            "--up-href",
            "java\tscript:alert(1)",
        ],
        vec!["--html-file", "out/a.html", "--up-href", "data:text/html,x"],
        vec![
            "--html-file",
            "out/a.html",
            "--up-href",
            "https://example.com/\n",
        ],
        vec![
            "--html-file",
            "out/a.html",
            "--up-href",
            "  JAVASCRIPT:alert(1)",
        ],
    ];
    for flags in cases {
        let mut args = vec!["generate", "--input", path(&a)];
        args.extend(flags);
        args.push("--json");
        let result = run(t.path(), &args);
        assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE", "{args:?}");
        assert!(!t.path().join("out").exists());
        assert!(!t.path().join("dir").exists());
    }
    for args in [
        vec!["show", "--html-file", "a.html", "--html", "dir", "--json"],
        vec![
            "show",
            "--html-file",
            "a.html",
            "--index-name",
            "index.html",
            "--json",
        ],
    ] {
        assert_eq!(data(&run(t.path(), &args))["error"]["code"], "DOCLI.USAGE");
    }
    let req = GenerateRequest {
        inputs: vec![InputSource::File(a.clone())],
        html_dir: Some(t.path().join("dir")),
        html_file: Some(t.path().join("out/a.html")),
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
    };
    assert!(generate(req).error.is_some());
    let req = ShowRequest {
        html_dir: Some(t.path().join("dir")),
        html_file: Some(t.path().join("out/a.html")),
        markdown: None,
        index_name: None,
    };
    assert!(show(req).error.is_some());
}

#[test]
fn four_packs_cover_implicit_explicit_multi_and_suppressed_links() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("a.json");
    let b = t.path().join("b.json");
    model(&a, "alpha");
    model(&b, "beta");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
        let template = root.join("templates/html").join(pack);
        let out = t.path().join(pack);
        let single = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--json",
            ],
        );
        assert!(single.status.success());
        let legacy = fs::read_to_string(out.join("index.html")).unwrap();
        let legacy_link = "<a class=\"crumb\" href=\"../\">Documentation</a>";
        assert_eq!(
            legacy.contains(legacy_link),
            pack == "default" || pack == "cli-doc",
            "{pack}"
        );
        let explicit = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--up-href",
                "../",
                "--up-label",
                "Documentation",
                "--json",
            ],
        );
        assert!(explicit.status.success());
        let html = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(html.contains(legacy_link), "{pack}");
        for flags in [
            vec!["--up-href", "../"],
            vec!["--up-label", "Documentation"],
        ] {
            let mut args = vec![
                "generate",
                "--input",
                path(&a),
                "--html",
                path(&out),
                "--template",
                path(&template),
            ];
            args.extend(flags);
            args.push("--json");
            assert!(run(t.path(), &args).status.success());
            assert!(
                fs::read_to_string(out.join("index.html"))
                    .unwrap()
                    .contains(legacy_link),
                "{pack}"
            );
        }
        let suppressed = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--no-up-link",
                "--json",
            ],
        );
        assert!(suppressed.status.success());
        let html = fs::read_to_string(out.join("index.html")).unwrap();
        assert!(!html.contains("class=\"crumb\""), "{pack}");
        assert!(html.contains("<header"));
        let multi = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--input",
                path(&b),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--index-name",
                "start.html",
                "--index-title",
                "Tools",
                "--json",
            ],
        );
        assert!(multi.status.success());
        for f in ["alpha.html", "beta.html"] {
            assert!(
                fs::read_to_string(out.join(f))
                    .unwrap()
                    .contains("<a class=\"crumb\" href=\"start.html\">Tools</a>"),
                "{pack}"
            );
        }
        let explicit = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--input",
                path(&b),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--up-href",
                "../../",
                "--up-label",
                "Home",
                "--json",
            ],
        );
        assert!(explicit.status.success());
        assert!(fs::read_to_string(out.join("alpha.html"))
            .unwrap()
            .contains("<a class=\"crumb\" href=\"../../\">Home</a>"));
        let noindex = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--input",
                path(&b),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--no-index",
                "--json",
            ],
        );
        assert!(noindex.status.success());
        assert!(fs::read_to_string(out.join("alpha.html"))
            .unwrap()
            .contains(legacy_link));
        let no_up = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--input",
                path(&b),
                "--html",
                path(&out),
                "--template",
                path(&template),
                "--no-up-link",
                "--json",
            ],
        );
        assert!(no_up.status.success());
        assert!(!fs::read_to_string(out.join("alpha.html"))
            .unwrap()
            .contains("class=\"crumb\""));
    }
}

#[test]
fn accepted_urls_and_escaped_values_render_safely() {
    let t = tempfile::tempdir().unwrap();
    let input = t.path().join("a.json");
    model(&input, "alpha");
    for href in [
        "../../",
        "https://example.com/a?x=1&y=2",
        "HTTP://example.com/",
        "mailto:person@example.com",
        "relative/path",
    ] {
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                "a.html",
                "--up-href",
                href,
                "--up-label",
                "A & \"B\"",
                "--json",
            ],
        );
        assert!(result.status.success(), "{href}");
        let html = fs::read_to_string(t.path().join("a.html")).unwrap();
        assert!(html.contains("A &amp; &quot;B&quot;"));
        if href.contains('&') {
            assert!(html.contains("&amp;"));
        }
    }
}
