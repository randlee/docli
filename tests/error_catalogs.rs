#![cfg(feature = "render")]

use docli::error_catalog;
use docli::ops::{generate, GenerateRequest, InputSource};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/error-catalog")
        .join(name)
}

fn write_json(dir: &Path, name: &str, value: &Value) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
    path
}

fn base_catalog(code: &str, shares_wire: bool) -> Value {
    json!({
        "schema":"sc-error/catalog/1",
        "crate":"demo",
        "version":"0.1.0",
        "classes":[{"name":"INPUT","description":"Input failures"}],
        "errors":[{
            "code":code,
            "crate":"demo",
            "module":"demo::errors",
            "class":"INPUT",
            "severity":"error",
            "message":"invalid {path}",
            "hint":"check {path}",
            "description":"The `path` is invalid.",
            "placeholders":[{"name":"path"}],
            "shares_wire":shares_wire
        }]
    })
}

fn overlay(code: &str, fields: Value) -> Value {
    json!({"schema":"sc-error/overlay/1","adapter":"demo-cli","codes":{code:fields}})
}

fn generate_request(
    temp: &Path,
    catalogs: Vec<PathBuf>,
    overlays: Vec<PathBuf>,
    directory: Option<PathBuf>,
) -> GenerateRequest {
    {
        let mut request = GenerateRequest::new(vec![InputSource::File(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/contract/model.json"),
        )]);
        request.html_dir = Some(temp.join("site"));
        request.html_file = None;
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
        request.error_catalogs = catalogs;
        request.error_overlays = overlays;
        request.error_catalog_dir = directory;
        request.schema_dir = None;
        request.schema_files = Vec::new();
        request.schema_membership = None;
        request.schema_history = Vec::new();
        request.schema_label = None;
        request.strict_links = false;
        request
    }
}

fn embedded_catalog(html: &str) -> Value {
    let marker = "<script id=\"docli-data\" type=\"application/json\">";
    let start = html.find(marker).unwrap() + marker.len();
    let end = start + html[start..].find("</script>").unwrap();
    serde_json::from_str(&html[start..end]).unwrap()
}

fn assert_invalid_generate(
    temp: &Path,
    catalogs: Vec<PathBuf>,
    overlays: Vec<PathBuf>,
) -> docli::contract::ErrorBody {
    let response = generate(generate_request(temp, catalogs, overlays, None));
    assert!(!response.ok);
    let error = response.error.unwrap();
    assert_eq!(error.code.as_str(), "DOCLI.INPUT_INVALID");
    assert!(!temp.join("site").exists());
    error
}

#[test]
fn sample_catalog_groups_shared_wire_and_applies_overlay() {
    let temp = tempfile::tempdir().unwrap();
    let catalog = error_catalog::load(
        &[fixture("catalog.sample.json")],
        &[fixture("overlay.sample.json")],
        None,
    )
    .unwrap();
    assert_eq!(catalog.len(), 2);
    let entry = catalog
        .iter()
        .find(|entry| entry.code == "DEMO_INPUT_INVALID")
        .unwrap();
    assert_eq!(entry.meaning, "invalid input {name}");
    assert_eq!(entry.alternative_messages, ["missing input {name}"]);
    assert_eq!(entry.exit_code, Some(2));
    assert_eq!(entry.class.as_deref(), Some("INPUT"));
    assert_eq!(entry.placeholders[0].name, "name");

    let rate_low = catalog
        .iter()
        .find(|entry| entry.code == "DEMO.RATE_LOW")
        .unwrap();
    assert_eq!(rate_low.meaning, "rate {rate} at slot {slot}");
    assert_eq!(rate_low.severity.as_deref(), Some("warning"));
    assert_eq!(rate_low.hint.as_deref(), Some("raise the rate"));
    assert_eq!(rate_low.description.as_deref(), Some(""));
    assert_eq!(rate_low.placeholders.len(), 2);
    assert_eq!(rate_low.placeholders[0].name, "rate");
    assert_eq!(rate_low.placeholders[0].kind.as_deref(), Some("f64"));
    assert_eq!(rate_low.placeholders[1].name, "slot");
    assert_eq!(rate_low.placeholders[1].kind.as_deref(), Some("usize"));
    assert_eq!(
        rate_low.placeholders[1].description.as_deref(),
        Some("Slot that was measured.")
    );

    let response = generate(generate_request(
        temp.path(),
        vec![fixture("catalog.sample.json")],
        vec![fixture("overlay.sample.json")],
        None,
    ));
    assert!(response.ok, "{:?}", response.error);
    let output = temp.path().join("site");
    let page = fs::read_to_string(output.join("index.html")).unwrap();
    let data = embedded_catalog(&page);
    assert_eq!(data["error_catalog"].as_array().unwrap().len(), 2);
    let index = fs::read_to_string(output.join("errors/index.html")).unwrap();
    assert!(index.contains("demo-cli"));
    assert!(index.contains("INPUT"));
    assert!(index.contains("severity-error"));
    assert!(index.contains("error-search"));
    let detail = fs::read_to_string(output.join("errors/demo-input-invalid.html")).unwrap();
    assert!(detail.contains("Alternative messages"));
    assert!(
        detail.contains("missing input") && detail.contains("error-placeholder\">{name}</code>")
    );
    assert!(detail.contains("DEMO_INPUT_INVALID"));
}

#[test]
fn catalog_schema_and_unknown_keys_are_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let mut catalog: Value =
        serde_json::from_slice(&fs::read(fixture("catalog.sample.json")).unwrap()).unwrap();
    catalog["errors"][0]["vendor_extension"] = json!({"kept":true});
    catalog["errors"][0]["placeholders"][0]["type"] = json!("path");
    catalog["errors"][0]["placeholders"][0]["description"] = json!("An input path.");
    catalog["errors"][0]["since"] = json!("0.1.0");
    catalog["errors"][0]["deprecated"] = json!("Use DEMO_INPUT_REJECTED instead.");
    catalog["classes"][0]["description"] = json!("Input failures");
    catalog["catalog_extension"] = json!({"kept":true});
    catalog["errors"][1]["vendor_variant"] = json!("kept");
    let catalog_path = write_json(temp.path(), "sample.errors.json", &catalog);
    let mut overlay_value: Value =
        serde_json::from_slice(&fs::read(fixture("overlay.sample.json")).unwrap()).unwrap();
    overlay_value["codes"]["DEMO_INPUT_INVALID"]["python_exception"] = json!("ValueError");
    overlay_value["codes"]["DEMO_INPUT_INVALID"]["future_overlay_value"] = json!("kept");
    overlay_value["catalog_extension"] = json!("kept");
    let overlay_path = write_json(temp.path(), "sample.overlay.json", &overlay_value);
    let entries = error_catalog::load(&[catalog_path], &[overlay_path], None).unwrap();
    let entry = entries
        .iter()
        .find(|entry| entry.code == "DEMO_INPUT_INVALID")
        .unwrap();
    assert_eq!(entry.extra["vendor_extension"]["kept"], true);
    assert_eq!(
        entry.catalog_metadata.as_ref().unwrap()["catalog_extension"]["kept"],
        true
    );
    assert_eq!(entry.catalog_metadata.as_ref().unwrap()["crate"], "demo");
    assert_eq!(entry.catalog_metadata.as_ref().unwrap()["version"], "0.1.0");
    assert_eq!(entry.placeholders[0].kind.as_deref(), Some("path"));
    assert_eq!(
        entry.placeholders[0].description.as_deref(),
        Some("An input path.")
    );
    assert_eq!(entry.since.as_deref(), Some("0.1.0"));
    assert_eq!(
        entry.deprecated.as_deref(),
        Some("Use DEMO_INPUT_REJECTED instead.")
    );
    assert_eq!(entry.class_description.as_deref(), Some("Input failures"));
    assert_eq!(entry.alternative_rows[0]["vendor_variant"], "kept");
    assert_eq!(entry.python_exception.as_deref(), Some("ValueError"));
    assert_eq!(
        entry.overlay_metadata["demo-cli"][0]["code"]["future_overlay_value"],
        "kept"
    );

    let bad = write_json(
        temp.path(),
        "bad.errors.json",
        &json!({
            "schema":"sc-error/catalog/1", "crate":"demo", "version":"1",
            "classes":[], "errors":[{"code":"BAD","severity":"fatal"}]
        }),
    );
    assert_invalid_generate(temp.path(), vec![bad], Vec::new());
}

#[test]
fn base_exit_status_maps_to_error_code_exit_code() {
    let temp = tempfile::tempdir().unwrap();
    let mut base = base_catalog("ERR_STATUS", false);
    base["errors"][0]["exit_status"] = json!(9);
    let catalog_path = write_json(temp.path(), "status.errors.json", &base);
    let entries = error_catalog::load(&[catalog_path], &[], None).unwrap();
    assert_eq!(entries[0].exit_code, Some(9));
}

#[test]
fn every_catalog_conflict_is_input_invalid() {
    let temp = tempfile::tempdir().unwrap();

    let mut unknown_major = base_catalog("ERR_UNKNOWN", false);
    unknown_major["schema"] = json!("sc-error/catalog/9");
    let unknown_path = write_json(temp.path(), "unknown.errors.json", &unknown_major);
    let unknown_error = assert_invalid_generate(temp.path(), vec![unknown_path], Vec::new());
    assert!(unknown_error.details["detail"]
        .as_str()
        .unwrap()
        .contains("sc-error/catalog/9"));

    let mut unknown_overlay = overlay("ERR_OVERLAY_UNKNOWN", json!({}));
    unknown_overlay["schema"] = json!("sc-error/overlay/9");
    let unknown_overlay_path = write_json(temp.path(), "unknown.overlay.json", &unknown_overlay);
    let overlay_error =
        assert_invalid_generate(temp.path(), Vec::new(), vec![unknown_overlay_path]);
    assert!(overlay_error.details["detail"]
        .as_str()
        .unwrap()
        .contains("sc-error/overlay/9"));

    let mut duplicate = base_catalog("ERR_REPEAT", false);
    let repeated_row = duplicate["errors"][0].clone();
    duplicate["errors"]
        .as_array_mut()
        .unwrap()
        .push(repeated_row);
    let duplicate_path = write_json(temp.path(), "duplicate.errors.json", &duplicate);
    assert_invalid_generate(temp.path(), vec![duplicate_path], Vec::new());

    let first = write_json(
        temp.path(),
        "first.errors.json",
        &base_catalog("ERR_CROSS", false),
    );
    let second = write_json(
        temp.path(),
        "second.errors.json",
        &base_catalog("ERR_CROSS", false),
    );
    assert_invalid_generate(temp.path(), vec![first, second], Vec::new());

    let mut base = base_catalog("ERR_OVERLAY", false);
    base["errors"][0]["exit_status"] = json!(3);
    let base_path = write_json(temp.path(), "overlay-base.errors.json", &base);
    let overlay_path = write_json(
        temp.path(),
        "mismatch.overlay.json",
        &overlay("ERR_OVERLAY", json!({"exit_status":4})),
    );
    assert_invalid_generate(temp.path(), vec![base_path], vec![overlay_path]);

    let mut base = base_catalog("ERR_EXCEPTION", false);
    base["errors"][0]["python_exception"] = json!("TypeError");
    let base_path = write_json(temp.path(), "exception-base.errors.json", &base);
    let overlay_path = write_json(
        temp.path(),
        "exception-mismatch.overlay.json",
        &overlay("ERR_EXCEPTION", json!({"python_exception":"ValueError"})),
    );
    assert_invalid_generate(temp.path(), vec![base_path], vec![overlay_path]);

    let base_path = write_json(
        temp.path(),
        "no-base.errors.json",
        &base_catalog("ERR_PRESENT", false),
    );
    let overlay_path = write_json(
        temp.path(),
        "orphan.overlay.json",
        &overlay("ERR_ABSENT", json!({"exit_status":2})),
    );
    assert_invalid_generate(temp.path(), vec![base_path], vec![overlay_path]);
}

#[test]
fn omitted_overlay_codes_render_as_varies_by_command() {
    let temp = tempfile::tempdir().unwrap();
    let catalog_path = write_json(
        temp.path(),
        "catalog.errors.json",
        &base_catalog("ERR_VARIES", false),
    );
    let overlay_path = write_json(
        temp.path(),
        "omitted.overlay.json",
        &json!({"schema":"sc-error/overlay/1","adapter":"demo-cli","codes":{},"omitted":["ERR_VARIES"]}),
    );
    let response = generate(generate_request(
        temp.path(),
        vec![catalog_path],
        vec![overlay_path],
        None,
    ));
    assert!(response.ok, "{:?}", response.error);
    let detail = fs::read_to_string(temp.path().join("site/errors/err-varies.html")).unwrap();
    assert!(detail.contains("varies by command"));
}

#[test]
fn catalog_directory_discovers_bases_and_overlays_and_absence_serializes_empty() {
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("docs/errors");
    write_json(
        &directory,
        "demo.errors.json",
        &base_catalog("ERR_DIR", false),
    );
    write_json(
        &directory,
        "demo.cli.overlay.json",
        &overlay("ERR_DIR", json!({"exit_status":7})),
    );
    let response = generate(generate_request(
        temp.path(),
        Vec::new(),
        Vec::new(),
        Some(directory),
    ));
    assert!(response.ok, "{:?}", response.error);
    let output = temp.path().join("site");
    let page = fs::read_to_string(output.join("index.html")).unwrap();
    assert_eq!(embedded_catalog(&page)["error_catalog"][0]["exit_code"], 7);

    let empty_temp = tempfile::tempdir().unwrap();
    let response = generate(generate_request(
        empty_temp.path(),
        Vec::new(),
        Vec::new(),
        None,
    ));
    assert!(response.ok, "{:?}", response.error);
    let page = fs::read_to_string(empty_temp.path().join("site/index.html")).unwrap();
    assert_eq!(embedded_catalog(&page)["error_catalog"], json!([]));
}

#[test]
fn real_sc_compose_catalogs_render_end_to_end() {
    let temp = tempfile::tempdir().unwrap();
    let real_dir = fixture("real");
    let catalog = error_catalog::load(&[], &[], Some(&real_dir)).unwrap();
    assert_eq!(catalog.len(), 150, "pinned sc-compose catalog entries");

    let response = generate(generate_request(
        temp.path(),
        Vec::new(),
        Vec::new(),
        Some(real_dir),
    ));
    assert!(response.ok, "{:?}", response.error);
    let output = temp.path().join("site");
    let cli_page = fs::read_to_string(output.join("index.html")).unwrap();
    assert!(!cli_page.contains("docli-error-catalog"));
    assert_eq!(
        embedded_catalog(&cli_page)["error_catalog"]
            .as_array()
            .unwrap()
            .len(),
        150
    );

    let error_dir = output.join("errors");
    let index = fs::read_to_string(error_dir.join("index.html")).unwrap();
    assert_eq!(index.matches("<tr data-error-row").count(), 150);
    assert!(index.contains("id=\"module-filter\""));
    assert!(index.contains("sc_composer::codes"));
    let detail_pages = fs::read_dir(&error_dir)
        .unwrap()
        .map(|item| item.unwrap().path())
        .filter(|path| path.file_name().unwrap() != "index.html")
        .collect::<Vec<_>>();
    assert_eq!(detail_pages.len(), 150);
    for code in ["BEADS_OUTPUT_PATH_INVALID", "BEADS_GRAPH_CONFLICT"] {
        let entry = catalog.iter().find(|entry| entry.code == code).unwrap();
        assert_eq!(entry.alternative_messages.len(), 1, "{code}");
    }
    let mut actual_names: Vec<_> = fs::read_dir(&error_dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    actual_names.sort();
    let expected_names: Vec<_> =
        include_str!("fixtures/error-catalog/sc-compose-1.11.0-filenames.txt")
            .lines()
            .collect();
    assert_eq!(actual_names, expected_names, "1.11.0 sc-compose filenames");

    let actual_names: std::collections::BTreeSet<_> = actual_names.into_iter().collect();
    let old_names: std::collections::BTreeSet<_> =
        include_str!("fixtures/error-catalog/sc-compose-0.4.0-filenames.txt")
            .lines()
            .map(str::to_owned)
            .collect();
    let removed_names = [
        "err-config-mode.html".to_owned(),
        "err-extract-invalid-request.html".to_owned(),
        "err-val-nested-array-unsupported.html".to_owned(),
    ]
    .into_iter()
    .collect();
    assert_eq!(
        old_names
            .difference(&actual_names)
            .cloned()
            .collect::<std::collections::BTreeSet<_>>(),
        removed_names,
        "only intentionally removed 0.4.0 codes may lose their detail filenames"
    );
    for page in detail_pages {
        let html = fs::read_to_string(page).unwrap();
        assert!(!html.contains("id=\"docli-data\""));
        // The largest detail page in the pinned 1.11.0 fixture set is 5,090 bytes.
        assert!(html.len() < 6_000, "unexpectedly large detail page");
    }
}

#[test]
fn repeated_code_requires_exactly_one_primary() {
    let temp = tempfile::tempdir().unwrap();
    let mut base = base_catalog("ERR_MULTIPLE_PRIMARY", false);
    let primary = base["errors"][0].clone();
    let mut shared = primary.clone();
    shared["shares_wire"] = json!(true);
    base["errors"]
        .as_array_mut()
        .unwrap()
        .extend([primary, shared]);
    let path = write_json(temp.path(), "duplicate.errors.json", &base);
    let typed: docli::input_error::InputError =
        error_catalog::load(std::slice::from_ref(&path), &[], None).unwrap_err();
    assert!(typed.to_string().contains("ERR_MULTIPLE_PRIMARY"));
    assert_eq!(typed.file, path.display().to_string());
    assert_eq!(typed.key, "");
    assert!(typed.detail.contains("ERR_MULTIPLE_PRIMARY"));
    let error = assert_invalid_generate(temp.path(), vec![path.clone()], vec![]);
    assert_eq!(error.details["file"], path.display().to_string());
    assert_eq!(error.details["key"], "");
    assert!(error.details["detail"]
        .as_str()
        .unwrap()
        .contains("ERR_MULTIPLE_PRIMARY"));
}

#[test]
fn orphan_omissions_and_conflicting_overlays_are_input_invalid() {
    let temp = tempfile::tempdir().unwrap();
    let base = write_json(
        temp.path(),
        "base.errors.json",
        &base_catalog("ERR_PRESENT", false),
    );
    let orphan = write_json(
        temp.path(),
        "orphan.overlay.json",
        &json!({"schema":"sc-error/overlay/1","adapter":"demo-cli","codes":{},"omitted":["ERR_MISSING"]}),
    );
    let error = assert_invalid_generate(temp.path(), vec![base.clone()], vec![orphan]);
    assert!(error.details["detail"]
        .as_str()
        .unwrap()
        .contains("ERR_MISSING"));
    for (field, first, second) in [
        ("exit_status", json!(2), json!(3)),
        ("python_exception", json!("First"), json!("Second")),
    ] {
        let one = write_json(
            temp.path(),
            "one.overlay.json",
            &overlay("ERR_PRESENT", json!({field:first})),
        );
        let two = write_json(
            temp.path(),
            "two.overlay.json",
            &overlay("ERR_PRESENT", json!({field:second})),
        );
        let error = assert_invalid_generate(temp.path(), vec![base.clone()], vec![one, two]);
        let cause = error.details["detail"].as_str().unwrap();
        assert!(
            cause.contains("ERR_PRESENT") && cause.contains(field),
            "{cause}"
        );
    }
}

#[test]
fn catalog_pages_preserve_index_and_use_stable_colliding_names() {
    let temp = tempfile::tempdir().unwrap();
    let mut base = base_catalog("INDEX", false);
    let row = base["errors"][0].clone();
    for code in ["A.B", "A_B", "C.D", "C_D"] {
        let mut next = row.clone();
        next["code"] = json!(code);
        base["errors"].as_array_mut().unwrap().push(next);
    }
    let path = write_json(temp.path(), "base.errors.json", &base);
    let response = generate(generate_request(
        temp.path(),
        vec![path.clone()],
        vec![],
        None,
    ));
    assert!(response.ok, "{:?}", response.error);
    let dir = temp.path().join("site/errors");
    let index = fs::read_to_string(dir.join("index.html")).unwrap();
    assert_eq!(index.matches("data-error-row data-module=").count(), 5);
    assert!(dir.join("index-2.html").exists());
    assert!(dir.join("a-b.html").exists() && dir.join("a-b-2.html").exists());
    assert!(dir.join("c-d.html").exists() && dir.join("c-d-2.html").exists());
    let pages = docli::render::error_catalog::render_pages(
        &error_catalog::load(&[path], &[], None).unwrap(),
    )
    .unwrap();
    let names: Vec<_> = pages.iter().map(|p| p.filename.clone()).collect();
    assert_eq!(names.len(), 6);
    assert!(names.contains(&"a-b.html".to_owned()));
    assert!(names.contains(&"a-b-2.html".to_owned()));
    assert!(names.contains(&"c-d.html".to_owned()));
    assert!(names.contains(&"c-d-2.html".to_owned()));
    let reverse = docli::render::error_catalog::render_pages(
        &error_catalog::load(
            &[write_json(temp.path(), "reverse.errors.json", &{
                base["errors"].as_array_mut().unwrap().reverse();
                base
            })],
            &[],
            None,
        )
        .unwrap(),
    )
    .unwrap();
    let reverse_names: Vec<_> = reverse.iter().map(|p| p.filename.clone()).collect();
    assert_eq!(names, reverse_names);
}
