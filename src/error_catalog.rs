//! Loading and merging versioned sc-error catalog and adapter overlay files.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::input_error::InputError;
use crate::schema::{ErrorCodePlaceholder, ErrorCodeSpec};

const CATALOG_SCHEMA: &str = include_str!("../tests/fixtures/error-catalog/catalog-1.schema.json");

/// Load, validate, and merge catalog and overlay paths.
pub fn load(
    catalogs: &[PathBuf],
    overlays: &[PathBuf],
    directory: Option<&Path>,
) -> Result<Vec<ErrorCodeSpec>, InputError> {
    load_inner(catalogs, overlays, directory)
}

fn load_inner(
    catalogs: &[PathBuf],
    overlays: &[PathBuf],
    directory: Option<&Path>,
) -> Result<Vec<ErrorCodeSpec>, InputError> {
    let (catalog_paths, overlay_paths) = collect_paths(catalogs, overlays, directory)?;
    if catalog_paths.is_empty() && overlay_paths.is_empty() {
        return Ok(Vec::new());
    }

    let schema: Value = serde_json::from_str(CATALOG_SCHEMA).map_err(|error| {
        invalid_file(
            Path::new("tests/fixtures/error-catalog/catalog-1.schema.json"),
            "",
            &format!("vendored catalog schema is invalid: {error}"),
        )
    })?;
    let base_validator = jsonschema::validator_for(&schema).map_err(|error| {
        invalid_file(
            Path::new("tests/fixtures/error-catalog/catalog-1.schema.json"),
            "",
            &format!("vendored catalog schema is invalid: {error}"),
        )
    })?;
    let overlay_schema = serde_json::json!({
        "$schema": schema["$schema"],
        "$defs": schema["$defs"],
        "$ref": "#/$defs/overlay"
    });
    let overlay_validator = jsonschema::validator_for(&overlay_schema).map_err(|error| {
        invalid_file(
            Path::new("tests/fixtures/error-catalog/catalog-1.schema.json"),
            "",
            &format!("vendored overlay schema is invalid: {error}"),
        )
    })?;

    let mut merged = BTreeMap::<String, ErrorCodeSpec>::new();
    let mut source_by_code = HashMap::<String, PathBuf>::new();
    for path in catalog_paths {
        let value = read_json(&path)?;
        ensure_schema_version(&value, "catalog", &path)?;
        validate_document(&base_validator, &value, &path)?;
        let catalog: RawCatalog = serde_json::from_value(value.clone())
            .map_err(|error| invalid_file(&path, "", &error.to_string()))?;
        let mut catalog_metadata = catalog._extra.clone();
        catalog_metadata.insert("crate".into(), Value::String(catalog._crate_name.clone()));
        catalog_metadata.insert("version".into(), Value::String(catalog._version.clone()));
        let catalog_metadata = Some(Value::Object(catalog_metadata));
        let class_info: HashMap<&str, &RawClass> = catalog
            .classes
            .iter()
            .map(|class| (class.name.as_str(), class))
            .collect();
        let mut rows = BTreeMap::<String, Vec<IndexedRawError>>::new();
        for error in catalog.errors {
            if let Some(previous) = source_by_code.get(&error.code) {
                return Err(invalid_file(
                    &path,
                    "",
                    &format!(
                        "error code {} is repeated across files {} and {}",
                        error.code,
                        previous.display(),
                        path.display()
                    ),
                ));
            }
            let indexed = error.with_raw_value();
            rows.entry(indexed.code.clone()).or_default().push(indexed);
        }
        for (code, mut group) in rows {
            source_by_code.insert(code.clone(), path.clone());
            if group.len() > 1 {
                let primary_count = group.iter().filter(|row| !row.shares_wire).count();
                if primary_count != 1 {
                    return Err(invalid_file(
                        &path,
                        "",
                        &format!(
                            "repeated error code {code} must include exactly one shares_wire: false row; all others must be shares_wire: true"
                        ),
                    ));
                }
            }
            let primary_index = group.iter().position(|row| !row.shares_wire).unwrap_or(0);
            let primary = group.remove(primary_index);
            let class = class_info.get(primary.class.as_str()).copied();
            let mut spec = primary.into_spec(class);
            spec.catalog_metadata = catalog_metadata.clone();
            for row in group {
                spec.alternative_messages.push(row.message.clone());
                spec.alternative_rows.push(row.raw);
            }
            merged.insert(code, spec);
        }
    }

    for path in overlay_paths {
        let value = read_json(&path)?;
        ensure_schema_version(&value, "overlay", &path)?;
        validate_document(&overlay_validator, &value, &path)?;
        let overlay: RawOverlay = serde_json::from_value(value.clone())
            .map_err(|error| invalid_file(&path, "", &error.to_string()))?;
        for (code, entry) in overlay.codes {
            let Some(spec) = merged.get_mut(&code) else {
                return Err(invalid_file(
                    &path,
                    "",
                    &format!("overlay code {code} has no base catalog entry"),
                ));
            };
            apply_overlay(spec, &entry, &overlay.adapter, &overlay.extra, &path)?;
        }
        for code in overlay.omitted {
            let Some(spec) = merged.get_mut(&code) else {
                return Err(invalid_file(
                    &path,
                    "",
                    &format!("omitted overlay code {code} has no base catalog entry"),
                ));
            };
            spec.exit_code_varies_by_command = Some(true);
        }
    }
    Ok(merged.into_values().collect())
}

fn collect_paths(
    catalogs: &[PathBuf],
    overlays: &[PathBuf],
    directory: Option<&Path>,
) -> Result<(Vec<PathBuf>, Vec<PathBuf>), InputError> {
    let mut catalogs = catalogs.to_vec();
    let mut overlays = overlays.to_vec();
    if let Some(directory) = directory {
        let entries = fs::read_dir(directory).map_err(|error| {
            invalid_file(directory, "", &format!("cannot read directory: {error}"))
        })?;
        let mut files = entries
            .map(|entry| {
                entry.map(|entry| entry.path()).map_err(|error| {
                    invalid_file(
                        directory,
                        "",
                        &format!("cannot read directory entry: {error}"),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        files.sort();
        for path in files {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if name.ends_with(".errors.json") {
                catalogs.push(path);
            } else if name.ends_with(".overlay.json") {
                overlays.push(path);
            }
        }
    }
    Ok((catalogs, overlays))
}

fn read_json(path: &Path) -> Result<Value, InputError> {
    let bytes = fs::read(path)
        .map_err(|error| invalid_file(path, "", &format!("cannot read file: {error}")))?;
    serde_json::from_slice(&bytes).map_err(|error| invalid_file(path, "", &error.to_string()))
}

fn ensure_schema_version(value: &Value, kind: &str, path: &Path) -> Result<(), InputError> {
    let version = value
        .get("schema")
        .and_then(Value::as_str)
        .unwrap_or("<missing>");
    let expected = match kind {
        "catalog" => "sc-error/catalog/1",
        "overlay" => "sc-error/overlay/1",
        _ => unreachable!(),
    };
    if version != expected {
        return Err(invalid_file(
            path,
            "",
            &format!(
                "unsupported {kind} schema version {version:?}; supported version is {expected}"
            ),
        ));
    }
    Ok(())
}

fn validate_document(
    validator: &jsonschema::Validator,
    value: &Value,
    path: &Path,
) -> Result<(), InputError> {
    if let Err(error) = validator.validate(value) {
        return Err(invalid_file(
            path,
            &error.instance_path().to_string(),
            &format!("schema validation failed: {error}"),
        ));
    }
    Ok(())
}

fn invalid_file(path: &Path, key: &str, reason: &str) -> InputError {
    InputError::new(path.display().to_string(), key, reason)
}

fn apply_overlay(
    spec: &mut ErrorCodeSpec,
    overlay: &RawOverlayEntry,
    adapter: &str,
    catalog_extra: &Map<String, Value>,
    path: &Path,
) -> Result<(), InputError> {
    if let Some(status) = overlay.exit_status {
        for base_key in ["exit_status", "exit_code"] {
            if let Some(base_status) = spec.extra.get(base_key).and_then(Value::as_i64) {
                if base_status != i64::from(status) {
                    return Err(invalid_file(
                        path,
                        "",
                        &format!(
                            "overlay {adapter} exit_status {status} disagrees with base {base_key} {base_status} for {}",
                            spec.code
                        ),
                    ));
                }
            }
        }
        if spec.exit_code.is_some_and(|previous| previous != status) {
            return Err(invalid_file(
                path,
                "",
                &format!(
                    "overlay exit_status disagrees with existing value for {}",
                    spec.code
                ),
            ));
        }
        spec.exit_code = Some(status);
    }
    if let Some(exception) = &overlay.python_exception {
        if let Some(base) = spec.extra.get("python_exception").and_then(Value::as_str) {
            if base != exception {
                return Err(invalid_file(
                    path,
                    "",
                    &format!(
                        "overlay {adapter} python_exception {exception:?} disagrees with base value {base:?} for {}",
                        spec.code
                    ),
                ));
            }
        }
        if spec
            .python_exception
            .as_ref()
            .is_some_and(|previous| previous != exception)
        {
            return Err(invalid_file(
                path,
                "",
                &format!(
                    "overlay python_exception disagrees with existing value for {}",
                    spec.code
                ),
            ));
        }
        spec.python_exception = Some(exception.clone());
    }
    if !catalog_extra.is_empty() || !overlay.extra.is_empty() {
        let instances = spec
            .overlay_metadata
            .entry(adapter.to_owned())
            .or_insert_with(|| serde_json::json!([]));
        instances
            .as_array_mut()
            .expect("overlay metadata array")
            .push(serde_json::json!({
                "catalog": catalog_extra,
                "code": overlay.extra,
            }));
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct RawCatalog {
    #[serde(rename = "crate")]
    _crate_name: String,
    #[serde(rename = "version")]
    _version: String,
    #[serde(default)]
    classes: Vec<RawClass>,
    errors: Vec<RawError>,
    #[serde(flatten)]
    _extra: Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct RawClass {
    name: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Debug, Deserialize, Serialize)]
struct RawError {
    code: String,
    #[serde(rename = "crate")]
    crate_name: String,
    module: String,
    class: String,
    severity: String,
    message: String,
    #[serde(default)]
    hint: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    since: Option<String>,
    #[serde(default)]
    deprecated: Option<String>,
    #[serde(default)]
    placeholders: Vec<ErrorCodePlaceholder>,
    #[serde(default)]
    shares_wire: bool,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Debug)]
struct IndexedRawError {
    raw: Value,
    code: String,
    crate_name: String,
    module: String,
    class: String,
    severity: String,
    message: String,
    hint: Option<String>,
    description: Option<String>,
    since: Option<String>,
    deprecated: Option<String>,
    placeholders: Vec<ErrorCodePlaceholder>,
    shares_wire: bool,
    extra: Map<String, Value>,
}

impl RawError {
    fn with_raw_value(self) -> IndexedRawError {
        let raw = serde_json::to_value(&self).expect("RawError values are serializable");
        IndexedRawError {
            raw,
            code: self.code,
            crate_name: self.crate_name,
            module: self.module,
            class: self.class,
            severity: self.severity,
            message: self.message,
            hint: self.hint,
            description: self.description,
            since: self.since,
            deprecated: self.deprecated,
            placeholders: self.placeholders,
            shares_wire: self.shares_wire,
            extra: self.extra,
        }
    }
}

impl IndexedRawError {
    fn into_spec(self, class: Option<&RawClass>) -> ErrorCodeSpec {
        let exit_code = self
            .extra
            .get("exit_status")
            .and_then(Value::as_i64)
            .and_then(|value| i32::try_from(value).ok());
        ErrorCodeSpec {
            code: self.code,
            meaning: self.message,
            exit_code,
            crate_name: Some(self.crate_name),
            module: Some(self.module),
            class: Some(self.class),
            class_description: class.and_then(|class| class.description.clone()),
            class_metadata: class.map(|class| {
                serde_json::to_value(class).expect("RawClass values are serializable")
            }),
            severity: Some(self.severity),
            hint: self.hint,
            description: self.description,
            since: self.since,
            deprecated: self.deprecated,
            python_exception: None,
            exit_code_varies_by_command: None,
            placeholders: self.placeholders,
            alternative_messages: Vec::new(),
            alternative_rows: Vec::new(),
            overlay_metadata: BTreeMap::new(),
            catalog_metadata: None,
            shares_wire: Some(self.shares_wire),
            extra: self.extra,
        }
    }
}

#[derive(Debug, Deserialize)]
struct RawOverlay {
    adapter: String,
    #[serde(default)]
    codes: BTreeMap<String, RawOverlayEntry>,
    #[serde(default)]
    omitted: Vec<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}

#[derive(Debug, Deserialize)]
struct RawOverlayEntry {
    #[serde(default)]
    exit_status: Option<i32>,
    #[serde(default)]
    python_exception: Option<String>,
    #[serde(flatten)]
    extra: Map<String, Value>,
}
