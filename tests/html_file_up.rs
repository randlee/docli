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
    assert_eq!(data(&nested)["data"]["html_dir"], "out");
    assert_eq!(
        data(&nested)["data"]["outputs"][0],
        json!({"kind":"html", "path":"out/nested.html", "bytes":bytes.len(), "sha256":hash(&bytes)})
    );
    assert_eq!(fs::read_dir(t.path().join("out")).unwrap().count(), 1);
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
    let req = {
        let mut request = GenerateRequest::new(vec![InputSource::File(a.clone())]);
        request.strict_links = false;
        request.html_dir = Some(t.path().join("dir"));
        request.html_file = Some(t.path().join("out/a.html"));
        request.up_href = None;
        request.up_label = None;
        request.no_up_link = false;
        request.preview = false;
        request.template = None;
        request.theme = None;
        request.markdown = None;
        request.index_name = None;
        request.index_title = None;
        request.no_index = false;
        request.cross_links = false;
        request.error_catalogs = Vec::new();
        request.error_overlays = Vec::new();
        request.error_catalog_dir = None;
        request.schema_dir = None;
        request.schema_files = Vec::new();
        request.schema_membership = None;
        request.schema_history = Vec::new();
        request.schema_label = None;
        request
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
        let untitled = run(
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
                "--json",
            ],
        );
        assert!(untitled.status.success());
        assert!(fs::read_to_string(out.join("alpha.html"))
            .unwrap()
            .contains("<a class=\"crumb\" href=\"index.html\">CLI Reference</a>"));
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
        "?q=a:b",
        "#a:b",
        "a/b:c",
        " https://example.com/",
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

#[test]
fn html_and_markdown_collisions_are_rejected_before_writing() {
    let t = tempfile::tempdir().unwrap();
    let input = t.path().join("model.json");
    model(&input, "alpha");
    for (html, markdown) in [
        ("same.out", "same.out"),
        ("out/a.html", "./out/./a.html"),
        ("out/a.html", "out/sub/../a.html"),
        ("site/cli/index.html", "site/cli/./index.html"),
    ] {
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                html,
                "--markdown",
                markdown,
                "--json",
            ],
        );
        assert_eq!(
            data(&result)["error"]["code"],
            "DOCLI.USAGE",
            "{html} {markdown}"
        );
        assert!(!t.path().join(html).exists());
    }
    let result = run(
        t.path(),
        &[
            "generate",
            "--input",
            path(&input),
            "--html",
            "site",
            "--markdown",
            "site/./index.html",
            "--json",
        ],
    );
    assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
    assert!(!t.path().join("site").exists());
    #[cfg(any(target_os = "macos", windows))]
    {
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                "Same.out",
                "--markdown",
                "same.OUT",
                "--json",
            ],
        );
        assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
        assert!(!t.path().join("Same.out").exists());
    }
    #[cfg(unix)]
    {
        std::fs::create_dir(t.path().join("real")).unwrap();
        std::os::unix::fs::symlink("real", t.path().join("alias")).unwrap();
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                "real/a.html",
                "--markdown",
                "alias/a.html",
                "--json",
            ],
        );
        assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
        assert!(!t.path().join("real/a.html").exists());
    }
}

#[test]
fn computed_index_href_encodes_filename_and_explicit_href_is_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("a.json");
    let b = t.path().join("b.json");
    let out = t.path().join("out");
    model(&a, "alpha");
    model(&b, "beta");
    for (index, encoded) in [
        ("c#.html", "c%23.html"),
        ("100%25.html", "100%2525.html"),
        ("café space.html", "caf%C3%A9%20space.html"),
    ] {
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--input",
                path(&b),
                "--html",
                path(&out),
                "--index-name",
                index,
                "--json",
            ],
        );
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        assert!(out.join(index).exists());
        let page = fs::read_to_string(out.join("alpha.html")).unwrap();
        assert!(page.contains(&format!("href=\"{encoded}\"")), "{page}");
    }
    let result = run(
        t.path(),
        &[
            "generate",
            "--input",
            path(&a),
            "--input",
            path(&b),
            "--html",
            path(&out),
            "--index-name",
            "c#.html",
            "--up-href",
            "custom#fragment",
            "--json",
        ],
    );
    assert!(result.status.success());
    assert!(fs::read_to_string(out.join("alpha.html"))
        .unwrap()
        .contains("href=\"custom#fragment\""));
}

#[test]
fn up_href_and_label_escape_as_one_attribute_in_all_packs() {
    let t = tempfile::tempdir().unwrap();
    let a = t.path().join("a.json");
    model(&a, "alpha");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for pack in ["default", "cli-doc", "quarto-docs", "fancytree-nav"] {
        let template = root.join("templates/html").join(pack);
        let out = t.path().join("page.html");
        let result = run(
            t.path(),
            &[
                "generate",
                "--input",
                path(&a),
                "--html-file",
                path(&out),
                "--template",
                path(&template),
                "--up-href",
                "x\"><script>alert(1)</script>",
                "--up-label",
                "<img src=x> & \"q\"",
                "--json",
            ],
        );
        assert!(result.status.success());
        let html = fs::read_to_string(&out).unwrap();
        assert!(html.contains("<a class=\"crumb\" href=\"x&quot;&gt;&lt;script&gt;alert(1)&lt;/script&gt;\">&lt;img src=x&gt; &amp; &quot;q&quot;</a>"),"{pack}");
    }
}

#[test]
fn file_identity_detects_dangling_symlinks_hardlinks_and_absolute_aliases() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let input = root.join("model.json");
    model(&input, "alpha");
    let target = root.join("absolute.html");
    let result = run(
        root,
        &[
            "generate",
            "--input",
            path(&input),
            "--html-file",
            path(&target),
            "--markdown",
            "./absolute.html",
            "--json",
        ],
    );
    assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
    assert!(!target.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;
        symlink("x.html", root.join("link.md")).unwrap();
        let result = run(
            root,
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                "x.html",
                "--markdown",
                "link.md",
                "--json",
            ],
        );
        assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
        assert!(!root.join("x.html").exists());
        symlink("x.md", root.join("link.html")).unwrap();
        let result = run(
            root,
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                "link.html",
                "--markdown",
                "x.md",
                "--json",
            ],
        );
        assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
        assert!(!root.join("x.md").exists());
    }
    fs::write(root.join("existing.html"), "original").unwrap();
    fs::hard_link(root.join("existing.html"), root.join("hard.md")).unwrap();
    let result = run(
        root,
        &[
            "generate",
            "--input",
            path(&input),
            "--html-file",
            "existing.html",
            "--markdown",
            "hard.md",
            "--json",
        ],
    );
    assert_eq!(data(&result)["error"]["code"], "DOCLI.USAGE");
    assert_eq!(fs::read(root.join("existing.html")).unwrap(), b"original");
    #[cfg(any(target_os = "macos", windows))]
    for (html, markdown) in [("É.html", "é.html"), ("café.html", "cafe\u{301}.html")] {
        let result = run(
            root,
            &[
                "generate",
                "--input",
                path(&input),
                "--html-file",
                html,
                "--markdown",
                markdown,
                "--json",
            ],
        );
        assert_eq!(
            data(&result)["error"]["code"],
            "DOCLI.USAGE",
            "{html} {markdown}"
        );
        assert!(!root.join(html).exists());
    }
    let result = run(
        root,
        &[
            "generate",
            "--input",
            path(&input),
            "--html-file",
            "distinct.html",
            "--markdown",
            "distinct.md",
            "--json",
        ],
    );
    assert!(result.status.success());
    let value = data(&result);
    for output in value["data"]["outputs"].as_array().unwrap() {
        let bytes = fs::read(root.join(output["path"].as_str().unwrap())).unwrap();
        assert_eq!(output["sha256"], hash(&bytes));
    }
}
