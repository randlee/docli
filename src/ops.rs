//! In-process `generate`, `show`, and `templates` operations shared by the CLI.
//!
//! These functions return the same [`Envelope`] the CLI serializes. They write
//! or read files, hash artifacts, and never print.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::contract::{Envelope, ErrorBody};
use crate::render;
use crate::schema::{CliModel, ModelIssue};
use crate::templates::{
    install_root, render_index_pack, render_pack, resolve_pack, BundledPackId,
    EmbeddedDefaultError, IndexEntry, IndexSubcommand, PackId, PackResolveError, RenderContext,
    RenderError, ResolvedLink, SwitcherPage, SwitcherSite, TemplateManifest, TemplateRef,
    ThemeKeySpec, ThemeMap, UnresolvedLink, UpLink,
};

/// Example `generate` argv included in `templates show`.
pub const EXAMPLE_GENERATE_ARGV: &[&str] = &[
    "docli",
    "generate",
    "--input",
    "model.json",
    "--preview",
    "--template",
    "default",
    "--theme",
    r##"{"accent":"#007acc"}"##,
];

/// Where `generate` reads the model JSON.
#[derive(Debug, Clone)]
pub enum InputSource {
    /// Read the model from stdin.
    Stdin,
    /// Read the model from this path.
    File(PathBuf),
    /// Export one model from a .NET project.
    DotnetProject(PathBuf),
}

/// One written or inspected artifact.
#[derive(Debug, Clone, Serialize)]
pub struct ArtifactReport {
    /// `"html"` or `"markdown"`.
    pub kind: &'static str,
    /// Path that was written or inspected.
    pub path: PathBuf,
    /// Byte length of the file contents.
    pub bytes: u64,
    /// Lowercase hex SHA-256 of the file contents.
    pub sha256: String,
}

/// Request for [`generate`].
#[derive(Debug, Clone, Default)]
#[non_exhaustive]
pub struct GenerateRequest {
    /// Model JSON sources, in output order.
    pub inputs: Vec<InputSource>,
    /// HTML output directory. `None` resolves to `site/cli` unless [`Self::preview`].
    pub html_dir: Option<PathBuf>,
    /// Exact single-page HTML output path.
    pub html_file: Option<PathBuf>,
    /// Explicit header target.
    pub up_href: Option<String>,
    /// Explicit header label.
    pub up_label: Option<String>,
    /// Suppress the header link.
    pub no_up_link: bool,
    /// Write HTML under a temporary `docli-preview-{pid}-{nanos}-{seq}` directory.
    ///
    /// Mutually exclusive with [`Self::html_dir`].
    pub preview: bool,
    /// Bundled pack or pack directory. `None` uses the embedded `default` pack.
    pub template: Option<TemplateRef>,
    /// Theme overrides. `None` uses pack defaults.
    pub theme: Option<ThemeMap>,
    /// Optional Markdown output path. Omitted means no Markdown file.
    pub markdown: Option<PathBuf>,
    /// Custom index filename when explicitly supplied.
    pub index_name: Option<String>,
    /// Custom index title when explicitly supplied.
    pub index_title: Option<String>,
    /// Omit the index for multiple inputs.
    pub no_index: bool,
    /// Render switcher navigation across the generated CLI pages.
    pub cross_links: bool,
    /// One or more base sc-error catalog files.
    pub error_catalogs: Vec<PathBuf>,
    /// One or more adapter overlay files.
    pub error_overlays: Vec<PathBuf>,
    /// Directory containing `*.errors.json` and `*.overlay.json` files.
    pub error_catalog_dir: Option<PathBuf>,
    /// Schema snapshot directory, mutually exclusive with `schema_files`.
    pub schema_dir: Option<PathBuf>,
    /// Explicit database/engine/file schema snapshots.
    pub schema_files: Vec<(String, String, PathBuf)>,
    /// Membership TOML applied to each database.
    pub schema_membership: Option<PathBuf>,
    /// Older schema directories in chronological order, paired with labels.
    pub schema_history: Vec<(String, PathBuf)>,
    /// Label for the current schema directory when history is supplied.
    pub schema_label: Option<String>,
    /// Fail before writing when an internal link cannot be resolved.
    pub strict_links: bool,
}

impl GenerateRequest {
    /// Construct a request for the provided input sources using default options.
    pub fn new(inputs: Vec<InputSource>) -> Self {
        Self {
            inputs,
            ..Self::default()
        }
    }
}

/// One model page written by a multi-input generation.
#[derive(Debug, Clone, Serialize)]
pub struct PageOutput {
    /// Root model name.
    pub name: String,
    /// Path of the generated HTML page.
    pub path: PathBuf,
    /// Byte length of the HTML page.
    pub bytes: u64,
    /// Lowercase hex SHA-256 of the HTML page.
    pub sha256: String,
}

/// Stable categories for schema completeness warnings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[non_exhaustive]
pub enum SchemaWarningCode {
    /// A table comment is missing.
    #[serde(rename = "DOCLI.SCHEMA.TABLE_COMMENT")]
    TableComment,
    /// A column comment is missing.
    #[serde(rename = "DOCLI.SCHEMA.COLUMN_COMMENT")]
    ColumnComment,
    /// A constraint has no name.
    #[serde(rename = "DOCLI.SCHEMA.UNNAMED_CONSTRAINT")]
    UnnamedConstraint,
    /// A definition is missing.
    #[serde(rename = "DOCLI.SCHEMA.DEFINITION")]
    Definition,
    /// The input has no release history.
    #[serde(rename = "DOCLI.SCHEMA.NO_HISTORY_LABELS")]
    NoHistoryLabels,
}

impl SchemaWarningCode {
    /// The stable wire code.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TableComment => "DOCLI.SCHEMA.TABLE_COMMENT",
            Self::ColumnComment => "DOCLI.SCHEMA.COLUMN_COMMENT",
            Self::UnnamedConstraint => "DOCLI.SCHEMA.UNNAMED_CONSTRAINT",
            Self::Definition => "DOCLI.SCHEMA.DEFINITION",
            Self::NoHistoryLabels => "DOCLI.SCHEMA.NO_HISTORY_LABELS",
        }
    }
    /// Suggested correction for this category.
    pub fn fix(self) -> &'static str {
        match self {
            Self::TableComment => "Add a table COMMENT and regenerate the snapshot.",
            Self::ColumnComment => "Add a column COMMENT and regenerate the snapshot.",
            Self::UnnamedConstraint => {
                "Name the constraint in the source schema and regenerate the snapshot."
            }
            Self::Definition => "Include the missing definition in the snapshot.",
            Self::NoHistoryLabels => {
                "Pass --schema-history and --schema-label to identify releases."
            }
        }
    }
}

/// Actionable warning about missing information in a committed schema snapshot.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct SchemaWarning {
    /// Stable machine-readable warning code.
    pub code: SchemaWarningCode,
    /// Logical snapshot name, optionally prefixed with its history label.
    pub snapshot: String,
    /// Table to inspect, when applicable.
    pub table: Option<String>,
    /// Missing field or item.
    pub field: String,
    /// Suggested correction to the source data.
    pub fix: &'static str,
}

impl SchemaWarning {
    /// Construct an actionable warning with the correction for its code.
    pub fn new(
        code: SchemaWarningCode,
        snapshot: String,
        table: Option<String>,
        field: String,
    ) -> Self {
        Self {
            code,
            snapshot,
            table,
            field,
            fix: code.fix(),
        }
    }
}

/// Successful `generate` response.
#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct GenerateResponse {
    /// Always `"generate"`.
    pub operation: &'static str,
    /// `"stdin"` or the input path.
    pub input: String,
    /// `CliModel.name` of the rendered model.
    pub model_name: String,
    /// Resolved HTML directory. In preview mode this is the temp directory.
    pub html_dir: PathBuf,
    /// Preview directory when [`GenerateRequest::preview`] is set; JSON `null` otherwise.
    pub preview_dir: Option<PathBuf>,
    /// Artifacts that were written.
    pub outputs: Vec<ArtifactReport>,
    /// Non-snapshot files encountered while walking a schema input directory.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ignored: Vec<String>,
    /// Database, logical table and engine counts when schema inputs are present.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schema: Option<serde_json::Value>,
    /// Missing schema information; present for schema generation even when empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub warnings: Option<Vec<SchemaWarning>>,
    /// Named pages for multi-input generation; omitted for a single input.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<Vec<PageOutput>>,
    /// Index page for multi-input generation, or null when omitted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<Option<PageOutput>>,
    /// Internal targets that could not be resolved; omitted when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unresolved_links: Vec<UnresolvedLink>,
}

/// Request for [`show`].
#[derive(Debug, Clone)]
pub struct ShowRequest {
    /// Exact HTML file to inspect.
    pub html_file: Option<PathBuf>,
    /// Custom index filename.
    pub index_name: Option<String>,
    /// HTML directory to inspect. Looks for `index.html` inside.
    pub html_dir: Option<PathBuf>,
    /// Markdown file to inspect.
    pub markdown: Option<PathBuf>,
}

/// Successful `show` response.
#[derive(Debug, Clone, Serialize)]
pub struct ShowResponse {
    /// Always `"show"`.
    pub operation: &'static str,
    /// Artifacts that were inspected.
    pub artifacts: Vec<ArtifactReport>,
}

/// One pack reported by [`templates_list`].
#[derive(Debug, Clone, Serialize)]
pub struct TemplateSummary {
    /// Pack id from `template.toml`.
    pub id: PackId,
    /// Display name.
    pub name: String,
    /// Pack version string.
    pub version: String,
    /// `embedded:<id>` for a compiled-in pack, or the directory of an extra pack.
    pub path: String,
}

/// Successful `templates list` response.
#[derive(Debug, Clone, Serialize)]
pub struct TemplatesListResponse {
    /// Always `"templates_list"`.
    pub operation: &'static str,
    /// Directory of optional extra packs (`<prefix>/share/docli/templates`).
    pub install_root: PathBuf,
    /// Embedded packs, then extra packs sorted by id.
    pub templates: Vec<TemplateSummary>,
}

/// Successful `templates show` response.
#[derive(Debug, Clone, Serialize)]
pub struct TemplatesShowResponse {
    /// Always `"templates_show"`.
    pub operation: &'static str,
    /// Pack id.
    pub id: PackId,
    /// Parsed `template.toml`.
    pub manifest: TemplateManifest,
    /// Theme keys from the manifest, in AUTHOR.md object form.
    pub theme_schema: BTreeMap<String, ThemeKeySpec>,
    /// Example `docli generate` argv for this pack.
    pub example_generate_argv: &'static [&'static str],
}

/// Successful `templates validate` response.
#[derive(Debug, Clone, Serialize)]
pub struct TemplatesValidateResponse {
    /// Always `"templates_validate"`.
    pub operation: &'static str,
    /// Pack id from the manifest.
    pub id: PackId,
    /// Directory that was validated.
    pub path: PathBuf,
    /// Always `true` on success. Failures use the error envelope.
    pub valid: bool,
}

/// Render the model and write HTML (and optional Markdown).
///
/// `--preview` and `html_dir` together are `DOCLI.USAGE`. Preview writes
/// `docli-preview-{pid}-{nanos}-{seq}/index.html` under the system temp
/// directory and sets both `html_dir` and `preview_dir` to that directory.
/// `{seq}` is a per-process counter so parallel calls do not share a path.
/// Otherwise `html_dir: None` resolves to `site/cli` and `preview_dir` is null.
///
/// Omitting `template` and `theme` renders the embedded `default` pack with its
/// default theme, the same bytes as [`crate::render::html::render`]. A write failure after
/// another file landed returns `DOCLI.IO` with `details.outputs_written`.
///
/// # Errors
///
/// Returns a failure envelope for usage, missing input, invalid JSON, I/O
/// errors, an unknown template, a filesystem pack that fails to render
/// (`DOCLI.TEMPLATE_INVALID`), or an embedded pack failure (`DOCLI.INTERNAL`).
pub fn generate(req: GenerateRequest) -> Envelope<GenerateResponse> {
    match generate_inner(req) {
        Ok(response) => Envelope::success(response),
        Err(error) => Envelope::failure(error),
    }
}

fn usage_problem(message: String, action: &str) -> ErrorBody {
    let mut error = ErrorBody::usage(action);
    error.details = serde_json::json!({ "cause": message });
    error.message = message;
    error
}

fn windows_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches([' ', '.']);
    crate::search::RESERVED_NAMES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(stem))
}

fn validate_index_name(name: &str) -> Result<(), ErrorBody> {
    if name.is_empty()
        || name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || Path::new(name).is_absolute()
        || name
            .chars()
            .any(|ch| ch.is_control() || "<>:\"|?*".contains(ch))
        || name.ends_with([' ', '.'])
        || windows_device_name(name)
    {
        return Err(usage_problem(
            format!("Invalid index filename: {name}"),
            "Use a bare filename",
        ));
    }
    Ok(())
}

fn validate_up_href(href: &str) -> Result<(), ErrorBody> {
    if href.chars().any(|ch| ch.is_ascii_control()) {
        return Err(usage_problem(
            "--up-href contains a control character".into(),
            "Use a safe URL",
        ));
    }
    let trimmed = href.trim_start_matches(' ');
    if let Some(colon) = trimmed.find(':') {
        let before = &trimmed[..colon];
        if !before.contains(['/', '?', '#']) {
            let allowed = ["http", "https", "mailto"]
                .iter()
                .any(|scheme| before.eq_ignore_ascii_case(scheme));
            if !allowed {
                return Err(usage_problem(
                    format!("Unsupported --up-href scheme: {before}"),
                    "Use a relative URL, http, https, or mailto",
                ));
            }
        }
    }
    Ok(())
}

// Resolve symlink components even when their final targets do not yet exist.
fn resolved_output_path(path: &Path) -> std::io::Result<PathBuf> {
    use std::collections::VecDeque;
    use std::ffi::OsString;
    use std::path::Component;

    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()?.join(path)
    };
    let mut pending: VecDeque<OsString> = absolute
        .components()
        .map(|c| c.as_os_str().to_os_string())
        .collect();
    let mut resolved = PathBuf::new();
    let mut hops = 0;
    while let Some(part) = pending.pop_front() {
        match Path::new(&part).components().next() {
            Some(Component::CurDir) => continue,
            Some(Component::ParentDir) => {
                resolved.pop();
                continue;
            }
            _ => {}
        }
        let candidate = resolved.join(&part);
        match std::fs::symlink_metadata(&candidate) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                hops += 1;
                if hops > 40 {
                    return Err(std::io::Error::other("too many output symlinks"));
                }
                let target = std::fs::read_link(&candidate)?;
                if target.is_absolute() {
                    resolved.clear();
                }
                for component in target.components().rev() {
                    pending.push_front(component.as_os_str().to_os_string());
                }
            }
            Ok(_) => {
                resolved = std::fs::canonicalize(&candidate)?;
            }
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                resolved = candidate;
            }
            Err(err) => return Err(err),
        }
    }
    Ok(resolved)
}

// Find the closest existing ancestor and the path components still to create.
fn existing_ancestor(path: &Path) -> std::io::Result<(PathBuf, Vec<std::ffi::OsString>)> {
    let mut current = path.to_path_buf();
    let mut missing = Vec::new();
    loop {
        match std::fs::metadata(&current) {
            Ok(_) => {
                missing.reverse();
                return Ok((current, missing));
            }
            Err(err)
                if matches!(
                    err.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                let name = current.file_name().ok_or(err)?.to_os_string();
                missing.push(name);
                if !current.pop() {
                    return Err(std::io::Error::other("no existing output ancestor"));
                }
            }
            Err(err) => return Err(err),
        }
    }
}

fn equivalent_name(a: &std::ffi::OsStr, b: &std::ffi::OsStr) -> bool {
    if cfg!(any(target_os = "macos", windows)) {
        use unicode_casefold::UnicodeCaseFold;
        use unicode_normalization::UnicodeNormalization;
        match (a.to_str(), b.to_str()) {
            (Some(a), Some(b)) => a.nfd().case_fold().nfd().eq(b.nfd().case_fold().nfd()),
            _ => a == b,
        }
    } else {
        a == b
    }
}

fn same_output_path(a: &Path, b: &Path) -> std::io::Result<bool> {
    let a = resolved_output_path(a)?;
    let b = resolved_output_path(b)?;
    let (a_ancestor, a_missing) = existing_ancestor(&a)?;
    let (b_ancestor, b_missing) = existing_ancestor(&b)?;
    if !same_file::is_same_file(&a_ancestor, &b_ancestor)? {
        return Ok(false);
    }
    Ok(a_missing.len() == b_missing.len()
        && a_missing
            .iter()
            .zip(&b_missing)
            .all(|(a, b)| equivalent_name(a, b)))
}

// Encode a filename as a single RFC 3986 URL path segment.
fn encode_path_segment(value: &str) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            result.push(char::from(byte));
        } else {
            write!(result, "%{byte:02X}").expect("writing to String");
        }
    }
    result
}

fn source_label(source: &InputSource) -> String {
    match source {
        InputSource::Stdin => "- (stdin)".to_owned(),
        InputSource::File(path) => path.display().to_string(),
        InputSource::DotnetProject(path) => format!("--dotnet-project {}", path.display()),
    }
}

struct SchemaInput {
    database: String,
    engine: String,
    path: PathBuf,
}

fn collect_schema_inputs(
    req: &GenerateRequest,
) -> Result<(Vec<SchemaInput>, Vec<String>), ErrorBody> {
    use std::fs;
    let mut inputs = Vec::<SchemaInput>::new();
    let mut ignored = Vec::new();
    if let Some(root) = &req.schema_dir {
        let entries = fs::read_dir(root).map_err(|e| {
            ErrorBody::committed_input_invalid(&root.display().to_string(), "", &e.to_string())
        })?;
        let mut databases = entries
            .map(|e| {
                e.map(|e| e.path()).map_err(|e| {
                    ErrorBody::committed_input_invalid(
                        &root.display().to_string(),
                        "",
                        &e.to_string(),
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        databases.sort();
        for dbpath in databases {
            if !dbpath.is_dir() {
                ignored.push(
                    dbpath
                        .strip_prefix(root)
                        .unwrap_or(&dbpath)
                        .display()
                        .to_string(),
                );
                continue;
            }
            let database = dbpath
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or_default()
                .to_owned();
            let entries = fs::read_dir(&dbpath).map_err(|e| {
                ErrorBody::committed_input_invalid(
                    &dbpath.display().to_string(),
                    "",
                    &e.to_string(),
                )
            })?;
            let mut files = entries
                .map(|e| {
                    e.map(|e| e.path()).map_err(|e| {
                        ErrorBody::committed_input_invalid(
                            &dbpath.display().to_string(),
                            "",
                            &e.to_string(),
                        )
                    })
                })
                .collect::<Result<Vec<_>, _>>()?;
            files.sort();
            for path in files {
                if path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.ends_with(".tbls.json"))
                {
                    let engine = path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or_default()
                        .trim_end_matches(".tbls.json")
                        .to_owned();
                    inputs.push(SchemaInput {
                        database: database.clone(),
                        engine,
                        path,
                    });
                } else {
                    ignored.push(
                        path.strip_prefix(root)
                            .unwrap_or(&path)
                            .display()
                            .to_string(),
                    );
                }
            }
        }
    } else {
        inputs = req
            .schema_files
            .iter()
            .map(|(database, engine, path)| SchemaInput {
                database: database.clone(),
                engine: engine.clone(),
                path: path.clone(),
            })
            .collect();
    }
    Ok((inputs, ignored))
}

fn load_schema_membership(
    path: Option<&Path>,
) -> Result<Option<crate::schema_snapshot::Membership>, ErrorBody> {
    use crate::schema_snapshot::Membership;
    use std::fs;
    if let Some(path) = path {
        let text = fs::read_to_string(path).map_err(|e| {
            ErrorBody::committed_input_invalid(&path.display().to_string(), "", &e.to_string())
        })?;
        let value: toml::Value = toml::from_str(&text).map_err(|e| {
            ErrorBody::committed_input_invalid(&path.display().to_string(), "", &e.to_string())
        })?;
        if !value.is_table() {
            return Err(ErrorBody::committed_input_invalid(
                &path.display().to_string(),
                "",
                "membership must be a TOML table",
            ));
        }
        let json = serde_json::to_value(value).map_err(|e| {
            ErrorBody::committed_input_invalid(&path.display().to_string(), "", &e.to_string())
        })?;
        let membership: Membership = serde_json::from_value(json).map_err(|e| {
            ErrorBody::committed_input_invalid(
                &path.display().to_string(),
                "/shared",
                &e.to_string(),
            )
        })?;
        Ok(Some(membership))
    } else {
        Ok(None)
    }
}

fn load_schema_inputs(
    req: &GenerateRequest,
) -> Result<(crate::schema_snapshot::SchemaSet, Vec<String>), ErrorBody> {
    use crate::schema_snapshot::{check_set, parse_snapshot, DatabaseSchema, SafeName, SchemaSet};
    use std::{collections::BTreeMap, fs};
    let (inputs, mut ignored) = collect_schema_inputs(req)?;
    if inputs.is_empty() {
        let file = req
            .schema_dir
            .as_ref()
            .map_or_else(|| "--schema".to_owned(), |p| p.display().to_string());
        return Err(ErrorBody::committed_input_invalid(
            &file,
            "",
            "no tbls JSON snapshots found",
        ));
    }
    let mut grouped = BTreeMap::<SafeName, Vec<crate::schema_snapshot::EngineSnapshot>>::new();
    let schema: serde_json::Value = serde_json::from_str(include_str!(
        "../spec/tbls.schema.json_schema.json"
    ))
    .map_err(|e| {
        ErrorBody::committed_input_invalid("spec/tbls.schema.json_schema.json", "", &e.to_string())
    })?;
    let validator = jsonschema::validator_for(&schema).map_err(|e| {
        ErrorBody::committed_input_invalid("spec/tbls.schema.json_schema.json", "", &e.to_string())
    })?;
    let db_reserved = crate::search::schema_reserved_names();
    for input in inputs {
        let file = schema_input_file(req.schema_dir.as_deref(), &input.path);
        let flag_input = req.schema_dir.is_none();
        let db = SafeName::parse(&input.database, &db_reserved).map_err(|e| {
            if flag_input {
                ErrorBody::usage(format!("invalid --schema database name: {e}"))
            } else {
                ErrorBody::committed_input_invalid(&file, "", &e)
            }
        })?;
        let eng = SafeName::parse(&input.engine, crate::search::RESERVED_NAMES).map_err(|e| {
            if flag_input {
                ErrorBody::usage(format!("invalid --schema engine name: {e}"))
            } else {
                ErrorBody::committed_input_invalid(&file, "", &e)
            }
        })?;
        let text = fs::read_to_string(&input.path)
            .map_err(|e| ErrorBody::committed_input_invalid(&file, "", &e.to_string()))?;
        let value: serde_json::Value = serde_json::from_str(&text)
            .map_err(|e| ErrorBody::committed_input_invalid(&file, "", &e.to_string()))?;
        if let Err(e) = validator.validate(&value) {
            return Err(ErrorBody::committed_input_invalid(
                &file,
                &e.instance_path().to_string(),
                &e.to_string(),
            ));
        }
        let snap = parse_snapshot(&text, &db, &eng)
            .map_err(|e| ErrorBody::committed_input_invalid(&file, &e.key, &e.detail))?;
        grouped.entry(db).or_default().push(snap);
    }
    let membership = load_schema_membership(req.schema_membership.as_deref())?;
    let mut databases = grouped
        .into_iter()
        .map(|(name, engines)| {
            let mut engines = engines;
            engines.sort_by(|a, b| a.engine.cmp(&b.engine));
            DatabaseSchema {
                name,
                engines,
                membership: membership.clone(),
            }
        })
        .collect::<Vec<_>>();
    databases.sort_by(|a, b| a.name.cmp(&b.name));
    let set = SchemaSet { databases };
    check_set(&set).map_err(|e| ErrorBody::committed_input_invalid(&e.file, &e.key, &e.detail))?;
    ignored.sort();
    Ok((set, ignored))
}

/// Load two committed schema directories and compare them without exposing filesystem paths.
pub fn diff_schema_dirs(
    old_dir: &Path,
    new_dir: &Path,
    fail_on: Option<&str>,
) -> Envelope<crate::diff::report::DiffReport> {
    let gate = match fail_on {
        None => None,
        Some("breaking") => Some(false),
        Some("unknown") => Some(true),
        Some(value) => {
            return Envelope::failure(ErrorBody::usage(format!(
                "unknown --fail-on value {value:?}"
            )))
        }
    };
    let load = |dir: &Path| {
        let mut request = GenerateRequest::new(Vec::new());
        request.schema_dir = Some(dir.to_path_buf());
        load_schema_inputs(&request).map(|(set, _)| set)
    };
    let old = match load(old_dir) {
        Ok(set) => set,
        Err(error) => return Envelope::failure(error),
    };
    let new = match load(new_dir) {
        Ok(set) => set,
        Err(error) => return Envelope::failure(error),
    };
    // The loader validates its inputs; the public diff API independently validates
    // callers that construct SchemaSet values directly.
    let report = match crate::diff::diff_schema(&old, &new, "old", "new") {
        Ok(report) => report,
        Err(e) => {
            return Envelope::failure(ErrorBody::committed_input_invalid(
                &e.file, &e.key, &e.detail,
            ))
        }
    };
    let failed = match gate {
        None => false,
        Some(false) => report.summary.breaking > 0,
        Some(true) => report.summary.breaking + report.summary.unknown > 0,
    };
    if failed {
        Envelope::failure(ErrorBody::diff_gate_failed(&report))
    } else {
        Envelope::success(report)
    }
}

fn schema_input_file(root: Option<&Path>, path: &Path) -> String {
    let path = root
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path);
    path.display().to_string().replace('\\', "/")
}

fn validate_schema_request(req: &GenerateRequest) -> Result<(), ErrorBody> {
    if req.schema_history.is_empty() != req.schema_label.is_none() {
        return Err(ErrorBody::usage(
            "--schema-history and --schema-label must be supplied together",
        ));
    }
    if !req.schema_history.is_empty() {
        if req.schema_dir.is_none() || !req.schema_files.is_empty() {
            return Err(ErrorBody::usage(
                "--schema-history requires --schema-dir as the newest state",
            ));
        }
        let mut names = std::collections::BTreeSet::new();
        let mut slugs = std::collections::BTreeSet::new();
        let reserved = crate::search::schema_reserved_names();
        for label in req
            .schema_history
            .iter()
            .map(|(label, _)| label)
            .chain(req.schema_label.iter())
        {
            crate::schema_snapshot::SafeName::parse(label, &reserved).map_err(|e| {
                ErrorBody::usage(format!("invalid schema history label {label:?}: {e}"))
            })?;
            if !names.insert(label.to_ascii_lowercase())
                || !slugs.insert(crate::search::slug(label))
            {
                return Err(ErrorBody::usage(format!(
                    "duplicate or colliding schema history label {label:?}"
                )));
            }
        }
        if req
            .schema_history
            .iter()
            .any(|(_, path)| path.as_os_str().is_empty())
        {
            return Err(ErrorBody::usage(
                "--schema-history requires a non-empty directory",
            ));
        }
    }
    if req.schema_dir.is_some() && !req.schema_files.is_empty() {
        return Err(ErrorBody::usage(
            "Pass either --schema-dir or --schema, not both",
        ));
    }
    if req.schema_membership.is_some() && req.schema_dir.is_none() && req.schema_files.is_empty() {
        return Err(ErrorBody::usage(
            "--schema-membership requires --schema-dir or --schema",
        ));
    }
    if req
        .schema_files
        .iter()
        .any(|(db, engine, path)| db.is_empty() || engine.is_empty() || path.as_os_str().is_empty())
    {
        return Err(ErrorBody::usage(
            "--schema expects <database>/<engine>=<FILE> with non-empty names and file",
        ));
    }
    Ok(())
}

fn validate_generate_request(req: &GenerateRequest) -> Result<bool, ErrorBody> {
    validate_schema_request(req)?;
    if req.html_file.is_some() && (req.html_dir.is_some() || req.preview || req.inputs.len() > 1) {
        return Err(usage_problem(
            "--html-file requires one input and cannot be combined with --html or --preview".into(),
            "Choose one HTML output mode",
        ));
    }
    if req.no_up_link && (req.up_href.is_some() || req.up_label.is_some()) {
        return Err(usage_problem(
            "--no-up-link cannot be combined with --up-href or --up-label".into(),
            "Choose a link or suppress it",
        ));
    }
    if let Some(href) = &req.up_href {
        validate_up_href(href)?;
    }
    if req.preview && req.html_dir.is_some() {
        return Err(ErrorBody::usage(
            "Pass either --preview or --html DIR, not both",
        ));
    }
    let has_schema_input = req.schema_dir.is_some() || !req.schema_files.is_empty();
    if req.inputs.is_empty() && !has_schema_input {
        return Err(usage_problem(
            "At least one input source is required".into(),
            "Provide an input source",
        ));
    }
    Ok(has_schema_input)
}

struct SchemaOutput {
    pages: Vec<render::schema::SchemaPage>,
    counts: Option<serde_json::Value>,
    ignored: Vec<String>,
    warnings: Option<Vec<SchemaWarning>>,
}

fn prepare_schema_output(
    req: &GenerateRequest,
    reference_style: Option<&str>,
) -> Result<SchemaOutput, ErrorBody> {
    let (pages, counts, ignored, warnings) = if let Some(reference_style) = reference_style {
        let (schemas, ignored) = load_schema_inputs(req)?;
        let mut warnings = schema_input_warnings(&schemas, req.schema_label.as_deref());
        if req.schema_history.is_empty() {
            warnings.push(SchemaWarning {
                code: SchemaWarningCode::NoHistoryLabels,
                snapshot: "current".into(),
                table: None,
                field: "history".into(),
                fix: SchemaWarningCode::NoHistoryLabels.fix(),
            });
        }
        let mut versions = Vec::new();
        for (label, dir) in &req.schema_history {
            let mut historic = (*req).clone();
            historic.schema_dir = Some(dir.clone());
            historic.schema_files.clear();
            historic.schema_membership = None;
            historic.schema_history.clear();
            historic.schema_label = None;
            let (set, _) = load_schema_inputs(&historic)?;
            warnings.extend(schema_input_warnings(&set, Some(label)));
            versions.push((label.clone(), set));
        }
        let mut history = Vec::new();
        if let Some(label) = &req.schema_label {
            versions.push((label.clone(), schemas.clone()));
            for pair in versions.windows(2) {
                history.push(render::schema::HistoryEntry {
                    label: pair[1].0.clone(),
                    report: crate::diff::diff_schema(
                        &pair[0].1, &pair[1].1, &pair[0].0, &pair[1].0,
                    )
                    .map_err(|e| ErrorBody::committed_input_invalid(&e.file, &e.key, &e.detail))?,
                });
            }
        }
        let (pages, counts) = render::schema::render_pages_with_history_style(
            &schemas,
            &versions,
            &history,
            reference_style,
            if req.inputs.is_empty() || req.no_index {
                None
            } else {
                Some(
                    req.html_file
                        .as_deref()
                        .and_then(Path::file_name)
                        .and_then(|v| v.to_str())
                        .or(req.index_name.as_deref())
                        .unwrap_or("index.html"),
                )
            },
        )
        .map_err(|error| match error {
            render::schema::SchemaRenderError::Collision {
                database,
                other,
                slug,
                file,
            } => ErrorBody::committed_input_invalid(
                &file,
                "",
                &format!("databases {other:?} and {database:?} both map to directory {slug:?}"),
            ),
            render::schema::SchemaRenderError::Shell(error) => error,
            render::schema::SchemaRenderError::Json(error) => {
                ErrorBody::internal(error.to_string())
            }
        })?;
        let counts =
            serde_json::to_value(counts).map_err(|error| ErrorBody::internal(error.to_string()))?;
        (pages, Some(counts), ignored, Some(warnings))
    } else {
        (Vec::new(), None, Vec::new(), None)
    };
    Ok(SchemaOutput {
        pages,
        counts,
        ignored,
        warnings,
    })
}

fn generate_schema_only(
    req: &GenerateRequest,
    loaded_catalog: &[crate::schema::ErrorCodeSpec],
    reference_style: Option<&str>,
    mut schema_pages: Vec<render::schema::SchemaPage>,
    schema_counts: Option<serde_json::Value>,
    ignored: Vec<String>,
    schema_warnings: Option<Vec<SchemaWarning>>,
) -> Result<GenerateResponse, ErrorBody> {
    let reference_style = reference_style
        .ok_or_else(|| ErrorBody::internal("schema style missing for schema-only generation"))?;
    let (html_dir, preview_dir) = html_destination(req);
    let mut outputs = Vec::new();
    let error_pages = render::error_catalog::render_pages_with_style(
        loaded_catalog,
        reference_style,
        "../schema/index.html",
        true,
        req.template
            .as_ref()
            .is_some_and(|t| *t != TemplateRef::bundled_default()),
    )?;
    add_error_navigation(&mut schema_pages, !loaded_catalog.is_empty())?;
    write_error_pages(&html_dir, error_pages, &mut outputs)?;
    write_schema_pages(&html_dir, schema_pages, &mut outputs)?;
    Ok(GenerateResponse {
        operation: "generate",
        input: "schema snapshots".into(),
        model_name: String::new(),
        html_dir,
        preview_dir,
        outputs,
        ignored,
        schema: schema_counts,
        warnings: schema_warnings,
        pages: None,
        index: None,
        unresolved_links: Vec::new(),
    })
}

fn validate_cli_request(req: &GenerateRequest) -> Result<(), ErrorBody> {
    if req.cross_links && req.inputs.len() == 1 {
        return Err(usage_problem(
            "--cross-links requires multiple inputs".into(),
            "Provide at least two CLI models or remove --cross-links",
        ));
    }
    if req.inputs.len() == 1
        && (req.index_name.is_some() || req.index_title.is_some() || req.no_index)
    {
        return Err(usage_problem(
            "Index flags require multiple inputs".into(),
            "Remove index flags or add another input",
        ));
    }
    let index_name = req.index_name.as_deref().unwrap_or("index.html");
    validate_index_name(index_name)?;
    let labels = req
        .inputs
        .iter()
        .map(source_label)
        .collect::<Vec<_>>()
        .join(", ");
    if req.inputs.len() > 1
        && req
            .inputs
            .iter()
            .any(|s| matches!(s, InputSource::DotnetProject(_)))
    {
        return Err(usage_problem(
            format!("--dotnet-project cannot be combined with --input: {labels}"),
            "Choose --input or --dotnet-project",
        ));
    }
    if req
        .inputs
        .iter()
        .filter(|s| matches!(s, InputSource::Stdin))
        .count()
        > 1
    {
        return Err(usage_problem(
            format!("stdin may occur only once: {labels}"),
            "Use stdin once",
        ));
    }
    if req.inputs.len() > 1 && req.markdown.is_some() {
        return Err(usage_problem(
            format!("--markdown cannot be used with multiple inputs: {labels}"),
            "Use one input or omit --markdown",
        ));
    }
    Ok(())
}

fn html_destination(req: &GenerateRequest) -> (PathBuf, Option<PathBuf>) {
    if let Some(path) = &req.html_file {
        (
            path.parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or(Path::new("."))
                .to_path_buf(),
            None,
        )
    } else if req.preview {
        let dir = preview_output_dir();
        (dir.clone(), Some(dir))
    } else {
        (
            req.html_dir
                .clone()
                .unwrap_or_else(|| PathBuf::from("site/cli")),
            None,
        )
    }
}

fn validate_output_collision(req: &GenerateRequest, html_dir: &Path) -> Result<(), ErrorBody> {
    if let Some(markdown) = &req.markdown {
        let html = req
            .html_file
            .clone()
            .unwrap_or_else(|| html_dir.join("index.html"));
        let collides = same_output_path(&html, markdown)
            .map_err(|err| ErrorBody::io(err.to_string(), markdown, None))?;
        if collides {
            return Err(usage_problem(
                format!(
                    "HTML and Markdown outputs resolve to the same path: {} and {}",
                    html.display(),
                    markdown.display()
                ),
                "Choose distinct output paths",
            ));
        }
    }
    Ok(())
}

struct CliModelInput {
    label: String,
    model: CliModel,
    slug: String,
}

fn load_cli_models(
    req: &GenerateRequest,
    index_name: &str,
) -> Result<Vec<CliModelInput>, ErrorBody> {
    let mut models = Vec::new();
    let mut names = BTreeMap::<String, String>::new();
    let mut slugs = BTreeMap::<String, String>::new();
    for source in &req.inputs {
        let (label, json) = if let InputSource::DotnetProject(project) = source {
            (
                format!("--dotnet-project {}", project.display()),
                dotnet_project_stdout(project)?,
            )
        } else {
            read_input(source)?
        };
        let model = validated_model_from_json(&json).map_err(|error| match error {
            ModelJsonError::Empty => match source {
                InputSource::DotnetProject(project) => export_stdout_error(
                    project,
                    "docli-dotnet project returned empty stdout",
                    "export host stdout was empty",
                ),
                _ => ErrorBody::input_invalid(&label, None),
            },
            ModelJsonError::Serde(cause) => match source {
                InputSource::DotnetProject(project) => export_stdout_error(
                    project,
                    "docli-dotnet project stdout is not CliModel JSON",
                    cause,
                ),
                _ => ErrorBody::input_invalid(&label, Some(&cause)),
            },
            ModelJsonError::Issue(issue) => ErrorBody::input_invalid_model_issue(&label, &issue),
        })?;
        let slug = crate::search::slug(&model.name);
        if req.inputs.len() > 1 {
            if slug.is_empty() {
                return Err(usage_problem(
                    format!("Empty page slug for '{}' in {label}", model.name),
                    "Choose a name with ASCII letters or digits",
                ));
            }
            if windows_device_name(&slug) {
                return Err(usage_problem(
                    format!("Page name '{slug}.html' is reserved on Windows: {label}"),
                    "Choose a different model name",
                ));
            }
            if !req.no_index && format!("{slug}.html").eq_ignore_ascii_case(index_name) {
                return Err(usage_problem(
                    format!("Page name '{index_name}' is reserved for the index: {label}"),
                    "Choose a different model name",
                ));
            }
            if let Some(first) = names.insert(model.name.clone(), label.clone()) {
                return Err(usage_problem(
                    format!(
                        "Duplicate root name '{}' in {first} and {label}",
                        model.name
                    ),
                    "Use distinct model names",
                ));
            }
            if let Some(first) = slugs.insert(slug.clone(), label.clone()) {
                return Err(usage_problem(
                    format!("Duplicate page name '{slug}.html' in {first} and {label}"),
                    "Use names with distinct page slugs",
                ));
            }
        }
        models.push(CliModelInput { label, model, slug });
    }
    Ok(models)
}

fn render_cli_model_pages(
    req: &GenerateRequest,
    models: &[CliModelInput],
    index_name: &str,
    has_schema_input: bool,
    has_errors: bool,
) -> Result<(Vec<String>, Vec<UnresolvedLink>), ErrorBody> {
    let multi = models.len() > 1;
    let default_href = if multi && !req.no_index {
        encode_path_segment(index_name)
    } else {
        "../".to_owned()
    };
    let default_label = if multi && !req.no_index {
        req.index_title.as_deref().unwrap_or("CLI Reference")
    } else {
        "Documentation"
    };
    let context = RenderContext {
        up: if req.no_up_link {
            None
        } else {
            Some(UpLink {
                href: req.up_href.clone().unwrap_or_else(|| default_href.clone()),
                label: req.up_label.clone().unwrap_or_else(|| default_label.into()),
                explicit: req.up_href.is_some() || req.up_label.is_some(),
            })
        },
        anchor_ids: multi,
        multi_input: multi,
        links: BTreeMap::new(),
        site: None,
    };
    let mut unresolved_links = Vec::new();
    let contexts: Vec<_> = models
        .iter()
        .map(|input| resolve_see_also(&input.model, models, multi, &mut unresolved_links))
        .collect();
    if req.strict_links && !unresolved_links.is_empty() {
        return Err(ErrorBody::unresolved_links(
            serde_json::to_value(&unresolved_links).expect("links serialize"),
        ));
    }
    let mut rendered = Vec::new();
    for (page_index, (model_input, links)) in models.iter().zip(contexts).enumerate() {
        let mut page_context = context.clone();
        page_context.links = links;
        page_context.site = req.cross_links.then(|| SwitcherSite {
            pages: models
                .iter()
                .enumerate()
                .map(|(index, input)| SwitcherPage {
                    name: input.model.name.clone(),
                    file: format!("{}.html", input.slug),
                    current: index == page_index,
                })
                .collect(),
        });
        let html = render_generate_html(
            &model_input.model,
            req.template.as_ref(),
            req.theme.as_ref(),
            &page_context,
        )?;
        rendered.push(add_reference_links(html, has_schema_input, has_errors)?);
    }
    Ok((rendered, unresolved_links))
}

fn render_cli_index(
    req: &GenerateRequest,
    models: &[CliModelInput],
    index_name: &str,
    has_schema_input: bool,
    has_errors: bool,
) -> Result<Option<String>, ErrorBody> {
    let multi = models.len() > 1;
    let index_html = if multi && !req.no_index {
        let entries: Vec<IndexEntry> = models
            .iter()
            .map(|input| {
                let anchors = crate::search::search_index_with_reserved(&input.model, true);
                let mut offset = 1;
                let subcommands = input
                    .model
                    .subcommands
                    .iter()
                    .map(|sub| {
                        let anchor = anchors[offset].anchor.clone();
                        offset += crate::search::search_index(sub).len();
                        IndexSubcommand {
                            name: sub.name.clone(),
                            anchor,
                        }
                    })
                    .collect();
                IndexEntry {
                    name: input.model.name.clone(),
                    file: format!("{}.html", input.slug),
                    version: input.model.version.clone(),
                    description: input.model.description.clone(),
                    usage: input.model.usage.clone(),
                    subcommands,
                }
            })
            .collect();
        let template = req
            .template
            .clone()
            .unwrap_or_else(TemplateRef::bundled_default);
        let pack = resolve_pack(&template).map_err(pack_failure)?;
        let empty = ThemeMap::new();
        Some(
            render_index_pack(
                &pack,
                &entries,
                req.theme.as_ref().unwrap_or(&empty),
                req.index_title.as_deref().unwrap_or("CLI Reference"),
                index_name,
            )
            .map_err(map_render_failure)?,
        )
    } else {
        None
    };
    let index_html = index_html
        .map(|html| add_reference_links(html, has_schema_input, has_errors))
        .transpose()?;
    Ok(index_html)
}

fn write_cli_model_pages(
    req: &GenerateRequest,
    models: &[CliModelInput],
    rendered: &[String],
    html_dir: &Path,
) -> Result<(Vec<ArtifactReport>, Vec<PageOutput>), ErrorBody> {
    let multi = models.len() > 1;
    let mut outputs = Vec::new();
    let mut pages = Vec::new();
    for (model_input, html) in models.iter().zip(rendered) {
        let path = req.html_file.clone().unwrap_or_else(|| {
            html_dir.join(if multi {
                format!("{}.html", model_input.slug)
            } else {
                "index.html".to_owned()
            })
        });
        if let Err(error) = write_file(&path, html.as_bytes()) {
            let written = if outputs.is_empty() {
                None
            } else {
                Some(serialize_artifacts(&outputs)?)
            };
            return Err(ErrorBody::io(error, &path, written));
        }
        let report = artifact("html", path, html.as_bytes());
        if multi {
            pages.push(PageOutput {
                name: model_input.model.name.clone(),
                path: report.path.clone(),
                bytes: report.bytes,
                sha256: report.sha256.clone(),
            });
        }
        outputs.push(report);
    }
    Ok((outputs, pages))
}

fn write_cli_index_and_markdown(
    req: &GenerateRequest,
    models: &[CliModelInput],
    html_dir: &Path,
    index_name: &str,
    index_html: Option<String>,
    outputs: &mut Vec<ArtifactReport>,
) -> Result<Option<PageOutput>, ErrorBody> {
    let mut index_page = None;
    if let Some(html) = index_html {
        let path = html_dir.join(index_name);
        if let Err(error) = write_file(&path, html.as_bytes()) {
            let written = serialize_artifacts(outputs)?;
            return Err(ErrorBody::io(error, &path, Some(written)));
        }
        let report = artifact("index", path, html.as_bytes());
        index_page = Some(PageOutput {
            name: req
                .index_title
                .clone()
                .unwrap_or_else(|| "CLI Reference".into()),
            path: report.path.clone(),
            bytes: report.bytes,
            sha256: report.sha256.clone(),
        });
        outputs.push(report);
    }
    if let Some(markdown_path) = &req.markdown {
        let markdown = render::markdown::render(&models[0].model);
        if let Err(error) = write_file(markdown_path, markdown.as_bytes()) {
            let written = serialize_artifacts(outputs)?;
            return Err(ErrorBody::io(error, markdown_path, Some(written)));
        }
        outputs.push(artifact(
            "markdown",
            markdown_path.clone(),
            markdown.as_bytes(),
        ));
    }
    Ok(index_page)
}

struct CliReferences<'a> {
    req: &'a GenerateRequest,
    models: &'a [CliModelInput],
    index_name: &'a str,
    has_schema_input: bool,
    error_catalog: &'a [crate::schema::ErrorCodeSpec],
    reference_style: Option<&'a str>,
}

fn write_cli_reference_pages(
    references: CliReferences<'_>,
    html_dir: &Path,
    mut schema_pages: Vec<render::schema::SchemaPage>,
    outputs: &mut Vec<ArtifactReport>,
) -> Result<(), ErrorBody> {
    let CliReferences {
        req,
        models,
        index_name,
        has_schema_input,
        error_catalog,
        reference_style,
    } = references;
    let error_style = if error_catalog.is_empty() {
        String::new()
    } else if let Some(style) = reference_style {
        style.to_owned()
    } else {
        render_reference_style(req)?
    };
    let root_file = req
        .html_file
        .as_deref()
        .and_then(Path::file_name)
        .and_then(|v| v.to_str())
        .unwrap_or(index_name);
    let error_crumb = if req.no_index && has_schema_input {
        "../schema/index.html".to_owned()
    } else if req.no_index {
        format!("../{}.html", models[0].slug)
    } else {
        format!("../{}", crate::templates::page::escape_html(root_file))
    };
    let error_pages = render::error_catalog::render_pages_with_style(
        error_catalog,
        &error_style,
        &error_crumb,
        has_schema_input,
        req.template
            .as_ref()
            .is_some_and(|t| *t != TemplateRef::bundled_default()),
    )?;
    add_error_navigation(&mut schema_pages, !error_catalog.is_empty())?;
    write_error_pages(html_dir, error_pages, outputs)?;
    write_schema_pages(html_dir, schema_pages, outputs)?;
    Ok(())
}

fn reference_style_for_generate(
    req: &GenerateRequest,
    has_schema_input: bool,
    has_errors: bool,
) -> Result<Option<String>, ErrorBody> {
    if has_schema_input || has_errors {
        Ok(Some(render_reference_style(req)?))
    } else {
        Ok(None)
    }
}

fn style_for_schema_input(
    has_schema_input: bool,
    reference_style: Option<&str>,
) -> Result<Option<&str>, ErrorBody> {
    match (has_schema_input, reference_style) {
        (true, Some(style)) => Ok(Some(style)),
        (true, None) => Err(ErrorBody::internal("schema style missing for schema input")),
        (false, _) => Ok(None),
    }
}

fn generate_inner(req: GenerateRequest) -> Result<GenerateResponse, ErrorBody> {
    let has_schema_input = validate_generate_request(&req)?;
    let loaded_catalog = crate::error_catalog::load(
        &req.error_catalogs,
        &req.error_overlays,
        req.error_catalog_dir.as_deref(),
    )
    .map_err(|error| ErrorBody::committed_input_invalid(&error.file, &error.key, &error.detail))?;
    let reference_style =
        reference_style_for_generate(&req, has_schema_input, !loaded_catalog.is_empty())?;
    let schema_reference_style =
        style_for_schema_input(has_schema_input, reference_style.as_deref())?;
    let SchemaOutput {
        pages: schema_pages,
        counts: schema_counts,
        ignored,
        warnings: schema_warnings,
    } = prepare_schema_output(&req, schema_reference_style)?;
    if req.inputs.is_empty() {
        return generate_schema_only(
            &req,
            &loaded_catalog,
            schema_reference_style,
            schema_pages,
            schema_counts,
            ignored,
            schema_warnings,
        );
    }
    validate_cli_request(&req)?;
    let index_name = req.index_name.as_deref().unwrap_or("index.html");
    let (html_dir, preview_dir) = html_destination(&req);
    validate_output_collision(&req, &html_dir)?;
    let mut models = load_cli_models(&req, index_name)?;
    if !loaded_catalog.is_empty() {
        for model_input in &mut models {
            model_input.model.error_catalog = loaded_catalog.clone();
        }
    }
    let error_catalog = loaded_catalog
        .is_empty()
        .then(|| {
            models
                .first()
                .map(|model_input| model_input.model.error_catalog.clone())
        })
        .flatten()
        .filter(|catalog| !catalog.is_empty())
        .unwrap_or(loaded_catalog);
    let multi = models.len() > 1;
    let (rendered, unresolved_links) = render_cli_model_pages(
        &req,
        &models,
        index_name,
        has_schema_input,
        !error_catalog.is_empty(),
    )?;
    let index_html = render_cli_index(
        &req,
        &models,
        index_name,
        has_schema_input,
        !error_catalog.is_empty(),
    )?;
    let (mut outputs, pages) = write_cli_model_pages(&req, &models, &rendered, &html_dir)?;
    write_cli_reference_pages(
        CliReferences {
            req: &req,
            models: &models,
            index_name,
            has_schema_input,
            error_catalog: &error_catalog,
            reference_style: reference_style.as_deref(),
        },
        &html_dir,
        schema_pages,
        &mut outputs,
    )?;
    let index_page = write_cli_index_and_markdown(
        &req,
        &models,
        &html_dir,
        index_name,
        index_html,
        &mut outputs,
    )?;
    Ok(GenerateResponse {
        operation: "generate",
        input: models[0].label.clone(),
        model_name: models[0].model.name.clone(),
        html_dir,
        preview_dir,
        outputs,
        ignored,
        schema: schema_counts,
        warnings: schema_warnings,
        pages: multi.then_some(pages),
        index: multi.then_some(index_page),
        unresolved_links,
    })
}

fn add_reference_links(mut html: String, schema: bool, errors: bool) -> Result<String, ErrorBody> {
    if !schema && !errors {
        return Ok(html);
    }
    let mut nav = String::from("<nav aria-label=\"References\">");
    if schema {
        nav.push_str("<a href=\"schema/index.html\">Schemas</a> ");
    }
    if errors {
        nav.push_str("<a href=\"errors/index.html\">Errors</a>");
    }
    nav.push_str("</nav>");
    let position = html
        .find("</header>")
        .ok_or_else(|| ErrorBody::internal("CLI header slot missing"))?;
    html.insert_str(position, &nav);
    Ok(html)
}
fn add_error_navigation(
    pages: &mut [render::schema::SchemaPage],
    has_errors: bool,
) -> Result<(), ErrorBody> {
    if !has_errors {
        return Ok(());
    }
    for page in pages {
        {
            let position = page
                .html
                .find(crate::render::reference_style::NAV_END)
                .ok_or_else(|| ErrorBody::internal("schema navigation slot missing"))?;
            let prefix = "../".repeat(page.path.components().count().saturating_sub(1));
            page.html.insert_str(
                position,
                &format!(
                    "<h2>Errors</h2><a href=\"{prefix}../errors/index.html\">Error catalog</a>"
                ),
            );
        }
    }
    Ok(())
}

fn schema_input_warnings(
    set: &crate::schema_snapshot::SchemaSet,
    label: Option<&str>,
) -> Vec<SchemaWarning> {
    let mut out = Vec::new();
    for db in &set.databases {
        for engine in &db.engines {
            let source = label
                .map(|v| format!("{v}/{}", engine.source))
                .unwrap_or_else(|| engine.source.clone());
            for table in &engine.tbls.tables {
                let mut warn = |code: SchemaWarningCode, field: String| {
                    out.push(SchemaWarning {
                        code,
                        snapshot: source.clone(),
                        table: Some(table.name.clone()),
                        field,
                        fix: code.fix(),
                    })
                };
                if table.comment.as_deref().is_none_or(|s| s.trim().is_empty()) {
                    warn(SchemaWarningCode::TableComment, "comment".into());
                }
                if table.def.as_deref().is_none_or(|s| s.trim().is_empty()) {
                    warn(SchemaWarningCode::Definition, "table.def".into());
                }
                for column in &table.columns {
                    if column
                        .comment
                        .as_deref()
                        .is_none_or(|s| s.trim().is_empty())
                    {
                        warn(
                            SchemaWarningCode::ColumnComment,
                            format!("columns.{}.comment", column.name),
                        );
                    }
                }
                for (number, constraint) in table.constraints.iter().enumerate() {
                    if engine.engine.as_str().eq_ignore_ascii_case("sqlite")
                        && constraint.name.starts_with("sqlite_autoindex")
                    {
                        continue;
                    }
                    if constraint.name.trim().is_empty() || constraint.name == "-" {
                        warn(
                            SchemaWarningCode::UnnamedConstraint,
                            format!("constraints[{number}].name"),
                        );
                    }
                    if constraint
                        .def
                        .as_deref()
                        .is_none_or(|s| s.trim().is_empty())
                    {
                        warn(
                            SchemaWarningCode::Definition,
                            format!("constraints[{number}].def"),
                        );
                    }
                }
                for index in &table.indexes {
                    if engine.engine.as_str().eq_ignore_ascii_case("sqlite")
                        && index.name.starts_with("sqlite_autoindex")
                    {
                        continue;
                    }
                    if index.def.as_deref().is_none_or(|s| s.trim().is_empty()) {
                        warn(
                            SchemaWarningCode::Definition,
                            format!("indexes.{}.def", index.name),
                        );
                    }
                }
                for trigger in &table.triggers {
                    if trigger.def.as_deref().is_none_or(|s| s.trim().is_empty()) {
                        warn(
                            SchemaWarningCode::Definition,
                            format!("triggers.{}.def", trigger.name),
                        );
                    }
                }
            }
        }
    }
    out
}

fn render_reference_style(req: &GenerateRequest) -> Result<String, ErrorBody> {
    let selector = req
        .template
        .clone()
        .unwrap_or_else(TemplateRef::bundled_default);
    let pack = resolve_pack(&selector).map_err(pack_failure)?;
    let empty = ThemeMap::new();
    let theme = req.theme.as_ref().unwrap_or(&empty);
    let selected = crate::templates::render_style(&pack, theme).map_err(map_render_failure)?;
    if selector == TemplateRef::bundled_default() {
        return Ok(selected);
    }
    let base_pack = resolve_pack(&TemplateRef::bundled_default()).map_err(pack_failure)?;
    let base = crate::templates::render_style(&base_pack, theme).map_err(map_render_failure)?;
    let base_shell = reference_base_shell(&base)?;
    let border_alias = if !pack.manifest.theme_schema.contains_key("border")
        && pack.manifest.theme_schema.contains_key("sidebar_border")
    {
        ":root{--border:var(--sidebar-border)}"
    } else {
        ""
    };
    let boundary = crate::render::reference_style::SELECTED_PACK_BOUNDARY;
    Ok(format!(
        "{base_shell}\n{boundary}\n{border_alias}{selected}"
    ))
}

fn reference_base_shell(base: &str) -> Result<&str, ErrorBody> {
    base.split_once(crate::render::reference_style::DEFAULT_MOBILE_BOUNDARY)
        .map(|(head, _)| head)
        .ok_or_else(|| ErrorBody::internal("default reference stylesheet boundary missing"))
}

fn serialize_artifacts(outputs: &[ArtifactReport]) -> Result<serde_json::Value, ErrorBody> {
    serde_json::to_value(outputs).map_err(|error| {
        ErrorBody::internal(format!("failed to serialize written artifacts: {error}"))
    })
}

fn write_error_pages(
    html_dir: &Path,
    pages: Vec<render::error_catalog::ErrorPage>,
    outputs: &mut Vec<ArtifactReport>,
) -> Result<(), ErrorBody> {
    for page in pages {
        let path = html_dir.join("errors").join(&page.filename);
        if let Err(error) = write_file(&path, page.html.as_bytes()) {
            let written = if outputs.is_empty() {
                None
            } else {
                Some(serialize_artifacts(outputs)?)
            };
            return Err(ErrorBody::io(error, &path, written));
        }
        outputs.push(artifact(page.kind.as_str(), path, page.html.as_bytes()));
    }
    Ok(())
}

fn write_schema_pages(
    html_dir: &Path,
    pages: Vec<render::schema::SchemaPage>,
    outputs: &mut Vec<ArtifactReport>,
) -> Result<(), ErrorBody> {
    for page in pages {
        let path = html_dir.join("schema").join(&page.path);
        if let Err(error) = write_file(&path, page.html.as_bytes()) {
            let written = if outputs.is_empty() {
                None
            } else {
                Some(serialize_artifacts(outputs)?)
            };
            return Err(ErrorBody::io(error, &path, written));
        }
        outputs.push(artifact(page.kind.as_str(), path, page.html.as_bytes()));
    }
    Ok(())
}

/// Flag name for `docli generate --dotnet-project`.
const DOTNET_PROJECT_FLAG: &str = "--dotnet-project";

/// Deadline for one `docli-dotnet project` invocation (its build and run).
const DOTNET_PROJECT_TIMEOUT: Duration = Duration::from_secs(180);

/// Positive seconds, at most one day, override [`DOTNET_PROJECT_TIMEOUT`].
const DOTNET_PROJECT_TIMEOUT_ENV: &str = "DOCLI_DOTNET_PROJECT_TIMEOUT_SECS";

/// Characters kept from the end of a collapsed child diagnostic.
///
/// `dotnet build` writes the banner first and the compiler error last. A
/// 240-character head keeps the banner. 1024 from the tail still fits an
/// error line whose project path is long, plus the build summary.
const DIAGNOSTIC_CHARS: usize = 1024;

/// Run `docli-dotnet project` for [`DOTNET_PROJECT_FLAG`] and return a temp JSON path.
///
/// Resolution uses an executable `docli-dotnet` on `PATH` when that file
/// exists. A non-executable file of that name does not block the repo DLL.
/// Otherwise it runs `dotnet` on
/// `dotnet/src/Docli.Tool/bin/Release/<tfm>/Docli.Tool.dll`, where `<tfm>` is
/// the `TargetFramework` in that tool project (the ADR-005 pin). The repo root
/// is the nearest ancestor of the running binary, then of the current
/// directory, that contains both `Cargo.toml` and the tool project. The child
/// is killed if it exceeds [`DOTNET_PROJECT_TIMEOUT`] (`DOCLI_DOTNET_PROJECT_TIMEOUT_SECS`
/// overrides that deadline). The returned file is the child stdout.
/// [`generate`] reads it as [`InputSource::File`].
///
/// # Errors
///
/// Returns `DOCLI.IO` when `docli-dotnet` or `dotnet` cannot be started, the
/// repo or Release DLL is missing, the tool `TargetFramework` contains a path
/// separator or `..`, the child exceeds the deadline, or the child exits
/// non-zero for a reason other than bad export JSON. Returns
/// `DOCLI.INPUT_INVALID` when the child stdout is empty, is not UTF-8, or is
/// not `CliModel` JSON, and when the child exits 2 and stderr reports an empty
/// or invalid JSON export. Those codes are the section 9 codes; the messages
/// name the export host or the subprocess.
pub fn materialize_dotnet_project(csproj: &Path) -> Result<PathBuf, ErrorBody> {
    let stdout = dotnet_project_stdout(csproj)?;
    reject_export_stdout(csproj, &stdout)?;

    let path = dotnet_project_temp_json();
    std::fs::write(&path, stdout.as_bytes())
        .map_err(|err| ErrorBody::io(err.to_string(), &path, None))?;
    Ok(path)
}

fn dotnet_project_stdout(csproj: &Path) -> Result<String, ErrorBody> {
    let output = run_dotnet_project(csproj)?;
    if !output.status.success() {
        let code = output.status.code().unwrap_or(-1);
        return Err(project_exit_error(
            csproj,
            code,
            &String::from_utf8_lossy(&output.stderr),
        ));
    }

    let stdout = String::from_utf8(output.stdout).map_err(|err| {
        export_stdout_error(
            csproj,
            "docli-dotnet project stdout was not UTF-8",
            err.to_string(),
        )
    })?;
    Ok(stdout)
}

fn reject_export_stdout(csproj: &Path, stdout: &str) -> Result<(), ErrorBody> {
    match validated_model_from_json(stdout) {
        Ok(_) => Ok(()),
        Err(ModelJsonError::Empty) => Err(export_stdout_error(
            csproj,
            "docli-dotnet project returned empty stdout",
            "export host stdout was empty",
        )),
        Err(ModelJsonError::Serde(cause)) => Err(export_stdout_error(
            csproj,
            "docli-dotnet project stdout is not CliModel JSON",
            cause,
        )),
        Err(ModelJsonError::Issue(issue)) => Err(ErrorBody::input_invalid_model_issue_with_action(
            &issue,
            format!(
                "Fix the export project {} and rerun docli generate {DOTNET_PROJECT_FLAG}",
                csproj.display()
            ),
        )),
    }
}

enum ModelJsonError {
    Empty,
    Serde(String),
    Issue(ModelIssue),
}

fn validated_model_from_json(json: &str) -> Result<CliModel, ModelJsonError> {
    if json.trim().is_empty() {
        return Err(ModelJsonError::Empty);
    }
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|err| ModelJsonError::Serde(err.to_string()))?;
    crate::schema::validate_reserved_shapes(&value).map_err(ModelJsonError::Issue)?;
    let model: CliModel =
        serde_json::from_str(json).map_err(|err| ModelJsonError::Serde(err.to_string()))?;
    model.validate().map_err(ModelJsonError::Issue)?;
    Ok(model)
}

fn resolve_see_also(
    model: &CliModel,
    models: &[CliModelInput],
    reserve: bool,
    unresolved_links: &mut Vec<UnresolvedLink>,
) -> BTreeMap<Vec<String>, Vec<ResolvedLink>> {
    fn visit(
        model: &CliModel,
        root: &str,
        path: &mut Vec<String>,
        targets: &BTreeMap<String, (String, BTreeMap<Vec<String>, String>)>,
        resolved: &mut BTreeMap<Vec<String>, Vec<ResolvedLink>>,
        unresolved_links: &mut Vec<UnresolvedLink>,
    ) {
        path.push(model.name.clone());
        if !model.see_also.is_empty() {
            let links = model
                .see_also
                .iter()
                .map(|item| {
                    if let Some(href) = &item.href {
                        return ResolvedLink {
                            href: Some(href.clone()),
                            unresolved: None,
                        };
                    }
                    let target_cli = item.cli.as_deref().unwrap_or(root);
                    let href = targets.get(target_cli).and_then(|(file, anchors)| {
                        let mut target_path = vec![target_cli.to_owned()];
                        target_path.extend(item.command.iter().cloned());
                        anchors.get(&target_path).map(|anchor| {
                            if target_cli == root {
                                format!("#{anchor}")
                            } else {
                                format!("{file}#{anchor}")
                            }
                        })
                    });
                    let unresolved = if href.is_none() {
                        Some(UnresolvedLink {
                            from: path.join(" "),
                            cli: item.cli.clone(),
                            command: item.command.clone(),
                        })
                    } else {
                        None
                    };
                    if let Some(item) = &unresolved {
                        unresolved_links.push(item.clone());
                    }
                    ResolvedLink { href, unresolved }
                })
                .collect();
            resolved.insert(path.clone(), links);
        }
        for child in &model.subcommands {
            visit(child, root, path, targets, resolved, unresolved_links);
        }
        path.pop();
    }
    let targets = models
        .iter()
        .map(|input| {
            (
                input.model.name.clone(),
                (
                    format!("{}.html", input.slug),
                    crate::search::command_anchors_by_path(&input.model, reserve),
                ),
            )
        })
        .collect();
    let mut resolved = BTreeMap::new();
    visit(
        model,
        &model.name,
        &mut Vec::new(),
        &targets,
        &mut resolved,
        unresolved_links,
    );
    resolved
}

fn export_stdout_error(csproj: &Path, message: &str, cause: impl Into<String>) -> ErrorBody {
    ErrorBody::input_invalid_with_action(
        message,
        cause,
        format!(
            "Make {} write one UTF-8 CliModel JSON document to stdout and rerun docli generate {DOTNET_PROJECT_FLAG}",
            csproj.display()
        ),
    )
}

fn project_exit_error(csproj: &Path, code: i32, stderr: &str) -> ErrorBody {
    let detail = one_line(stderr);
    let detail = if detail.is_empty() {
        "no stderr".to_owned()
    } else {
        detail
    };
    // Classify on the full stderr. The stored cause is the tail, which can
    // drop a leading `json parse failed` once the compiler text is long.
    if code == 2 && stderr_reports_invalid_export(stderr) {
        let message = if stderr.to_ascii_lowercase().contains("empty") {
            "docli-dotnet project returned empty stdout"
        } else {
            "docli-dotnet project stdout is not CliModel JSON"
        };
        return export_stdout_error(csproj, message, detail);
    }
    ErrorBody::io_with_action(
        format!("docli-dotnet project exited {code}"),
        detail,
        format!(
            "Fix the export project {} and rerun docli generate {DOTNET_PROJECT_FLAG}",
            csproj.display()
        ),
    )
}

/// Section 9: exit 2 plus an empty or invalid JSON export is `DOCLI.INPUT_INVALID`.
///
/// Other non-zero exits stay `DOCLI.IO`. The phrases are the tool's stderr
/// (`empty export stdout`, `json parse failed`) and the same conditions in prose.
fn stderr_reports_invalid_export(detail: &str) -> bool {
    let lower = detail.to_ascii_lowercase();
    lower.contains("empty export stdout")
        || lower.contains("json parse failed")
        || lower.contains("empty stdout")
        || lower.contains("not climodel")
        || lower.contains("invalid json")
}

fn run_dotnet_project(csproj: &Path) -> Result<std::process::Output, ErrorBody> {
    let mut command = command_for_dotnet_project(csproj)?;
    command
        .arg("--project")
        .arg(csproj)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = ProjectChild::spawn(&mut command, csproj)?;
    let timeout = project_timeout();
    let start = Instant::now();
    run_project_with(
        &mut child,
        csproj,
        timeout,
        || start.elapsed(),
        || std::thread::sleep(Duration::from_millis(20)),
    )
}

// Own the child and its pipe readers together so timeout cleanup always kills
// and reaps the process before collecting the captured output.
struct ProjectChild {
    child: Child,
    stdout: Option<std::thread::JoinHandle<Vec<u8>>>,
    stderr: Option<std::thread::JoinHandle<Vec<u8>>>,
}

impl ProjectChild {
    fn spawn(command: &mut Command, csproj: &Path) -> Result<Self, ErrorBody> {
        let mut child = command
            .spawn()
            .map_err(|err| start_failure(command, err, csproj))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        Ok(Self {
            child,
            stdout: Some(std::thread::spawn(move || read_pipe(stdout))),
            stderr: Some(std::thread::spawn(move || read_pipe(stderr))),
        })
    }
}

trait ProjectChildLike {
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>>;
    fn kill_tree(&mut self);
    fn wait(&mut self);
    fn collect(&mut self) -> (Vec<u8>, Vec<u8>);
}

impl ProjectChildLike for ProjectChild {
    fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }

    fn kill_tree(&mut self) {
        kill_child_tree(&mut self.child);
    }

    fn wait(&mut self) {
        let _ = self.child.wait();
    }

    fn collect(&mut self) -> (Vec<u8>, Vec<u8>) {
        let stdout = join_bytes(self.stdout.take().expect("stdout reader"));
        let stderr = join_bytes(self.stderr.take().expect("stderr reader"));
        (stdout, stderr)
    }
}

fn run_project_with(
    child: &mut impl ProjectChildLike,
    csproj: &Path,
    timeout: Duration,
    mut now: impl FnMut() -> Duration,
    mut pause: impl FnMut(),
) -> Result<std::process::Output, ErrorBody> {
    let deadline = now() + timeout;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if now() >= deadline => {
                child.kill_tree();
                child.wait();
                let (_, stderr) = child.collect();
                return Err(project_timeout_error(csproj, timeout, &stderr));
            }
            Ok(None) => pause(),
            Err(err) => {
                child.kill_tree();
                child.wait();
                let _ = child.collect();
                return Err(ErrorBody::io_with_action(
                    "failed to wait for docli-dotnet",
                    err.to_string(),
                    format!(
                        "Rerun docli generate {DOTNET_PROJECT_FLAG} for {}",
                        csproj.display()
                    ),
                ));
            }
        }
    };
    let (stdout, stderr) = child.collect();
    Ok(std::process::Output {
        status,
        stdout,
        stderr,
    })
}

fn read_pipe(pipe: Option<impl Read>) -> Vec<u8> {
    let mut buf = Vec::new();
    if let Some(mut pipe) = pipe {
        let _ = pipe.read_to_end(&mut buf);
    }
    buf
}

fn join_bytes(handle: std::thread::JoinHandle<Vec<u8>>) -> Vec<u8> {
    handle.join().unwrap_or_default()
}

fn project_timeout() -> Duration {
    timeout_from_env(std::env::var(DOTNET_PROJECT_TIMEOUT_ENV).ok().as_deref())
}

fn timeout_from_env(raw: Option<&str>) -> Duration {
    let Some(seconds) = raw.map(str::trim).and_then(|text| text.parse::<u64>().ok()) else {
        return DOTNET_PROJECT_TIMEOUT;
    };
    if seconds == 0 || seconds > 24 * 60 * 60 {
        return DOTNET_PROJECT_TIMEOUT;
    }
    Duration::from_secs(seconds)
}

fn project_timeout_error(csproj: &Path, timeout: Duration, stderr: &[u8]) -> ErrorBody {
    let detail = one_line(&String::from_utf8_lossy(stderr));
    let detail = if detail.is_empty() {
        format!("no stderr after {}s", timeout.as_secs())
    } else {
        detail
    };
    ErrorBody::io_with_action(
        format!("docli-dotnet project timed out after {}s", timeout.as_secs()),
        detail,
        format!(
            "The export project {} did not finish within {}s. Fix the project or raise {DOTNET_PROJECT_TIMEOUT_ENV}, then rerun docli generate {DOTNET_PROJECT_FLAG}",
            csproj.display(),
            timeout.as_secs()
        ),
    )
}

fn kill_child_tree(child: &mut Child) {
    #[cfg(unix)]
    {
        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        if let Ok(pid) = i32::try_from(child.id()) {
            // SAFETY: `pid` is the child spawned as a new process-group leader.
            // A negative pid delivers SIGKILL (9) to that group, including
            // processes the child started in the same group.
            unsafe {
                let _ = kill(-pid, 9);
            }
        }
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill")
            .args(["/F", "/T", "/PID", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    let _ = child.kill();
}

fn start_failure(command: &Command, err: std::io::Error, csproj: &Path) -> ErrorBody {
    let program = command.get_program().to_string_lossy();
    ErrorBody::io_with_action(
        format!("failed to start {program}"),
        err.to_string(),
        format!(
            "Install docli-dotnet on PATH, or install the .NET SDK and build with `dotnet build dotnet/Docli.sln -c Release`, then rerun docli generate {DOTNET_PROJECT_FLAG} for {}",
            csproj.display()
        ),
    )
}

fn command_for_dotnet_project(csproj: &Path) -> Result<Command, ErrorBody> {
    if let Some(tool) = docli_dotnet_on_path() {
        let mut command = Command::new(tool);
        command.arg("project");
        return Ok(command);
    }

    let Some(repo) = find_repo_root() else {
        return Err(missing_dotnet_tool(csproj, None));
    };
    let dll = release_tool_dll(&repo)?;
    if !dll.is_file() {
        return Err(missing_dotnet_tool(csproj, Some(dll)));
    }
    let mut command = Command::new("dotnet");
    command.arg(&dll).arg("project");
    Ok(command)
}

fn missing_dotnet_tool(csproj: &Path, expected_dll: Option<PathBuf>) -> ErrorBody {
    let (location, action) = match &expected_dll {
        Some(dll) => (
            format!(
                "docli-dotnet was not on PATH and {} was not found",
                dll.display()
            ),
            format!(
                "Build with `dotnet build dotnet/Docli.sln -c Release` from the docli repo, or install docli-dotnet on PATH, then rerun docli generate {DOTNET_PROJECT_FLAG} for {}",
                csproj.display()
            ),
        ),
        None => (
            "docli-dotnet was not on PATH and the repo root could not be resolved".to_owned(),
            format!(
                "Install docli-dotnet on PATH, then rerun docli generate {DOTNET_PROJECT_FLAG} for {}",
                csproj.display()
            ),
        ),
    };
    ErrorBody::io_with_action("docli-dotnet was not found", location, action)
}

fn docli_dotnet_on_path() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|path_var| executable_docli_dotnet_on_path(&path_var))
}

fn executable_docli_dotnet_on_path(path_var: &std::ffi::OsStr) -> Option<PathBuf> {
    let file_name = if cfg!(windows) {
        "docli-dotnet.exe"
    } else {
        "docli-dotnet"
    };
    std::env::split_paths(path_var)
        .map(|dir| dir.join(file_name))
        .find(|candidate| is_executable_file(candidate))
}

fn is_executable_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn find_repo_root() -> Option<PathBuf> {
    let mut starts = Vec::new();
    // The binary's checkout wins. cwd is the fallback for a `docli` that is
    // not sitting inside a checkout (for example `cargo install`).
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            starts.push(parent.to_path_buf());
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        starts.push(cwd);
    }
    repo_root_from(&starts)
}

fn repo_root_from(starts: &[PathBuf]) -> Option<PathBuf> {
    for start in starts {
        for ancestor in start.ancestors() {
            if ancestor.join("Cargo.toml").is_file()
                && ancestor
                    .join("dotnet/src/Docli.Tool/Docli.Tool.csproj")
                    .is_file()
            {
                return Some(ancestor.to_path_buf());
            }
        }
    }
    None
}

fn release_tool_dll(repo: &Path) -> Result<PathBuf, ErrorBody> {
    let csproj = repo.join("dotnet/src/Docli.Tool/Docli.Tool.csproj");
    let tfm = tool_target_framework(&csproj)?;
    Ok(repo
        .join("dotnet/src/Docli.Tool/bin/Release")
        .join(tfm)
        .join("Docli.Tool.dll"))
}

fn tool_target_framework(csproj: &Path) -> Result<String, ErrorBody> {
    let text = std::fs::read_to_string(csproj).map_err(|err| {
        ErrorBody::io(
            format!(
                "docli generate {DOTNET_PROJECT_FLAG} could not read {}: {err}",
                csproj.display()
            ),
            csproj,
            None,
        )
    })?;
    let Some(rest) = text.split_once("<TargetFramework>") else {
        return Err(ErrorBody::io(
            format!(
                "docli generate {DOTNET_PROJECT_FLAG} found no TargetFramework in {}",
                csproj.display()
            ),
            csproj,
            None,
        ));
    };
    let Some(tfm) = rest.1.split_once("</TargetFramework>") else {
        return Err(ErrorBody::io(
            format!(
                "docli generate {DOTNET_PROJECT_FLAG} found an unclosed TargetFramework in {}",
                csproj.display()
            ),
            csproj,
            None,
        ));
    };
    let tfm = tfm.0.trim();
    if tfm.is_empty() {
        return Err(ErrorBody::io(
            format!(
                "docli generate {DOTNET_PROJECT_FLAG} found an empty TargetFramework in {}",
                csproj.display()
            ),
            csproj,
            None,
        ));
    }
    // The TFM is one path segment under bin/Release. A separator or `..`
    // would leave that directory when the Release DLL is probed.
    if tfm.contains(['/', '\\']) || tfm.contains("..") {
        return Err(ErrorBody::io(
            format!(
                "docli generate {DOTNET_PROJECT_FLAG} rejected TargetFramework {tfm:?} in {}: \
                 a framework moniker cannot contain a path separator or '..'",
                csproj.display()
            ),
            csproj,
            None,
        ));
    }
    Ok(tfm.to_owned())
}

fn dotnet_project_temp_json() -> PathBuf {
    static NEXT_MODEL: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT_MODEL.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "docli-dotnet-project-{}-{nanos}-{seq}.json",
        std::process::id()
    ))
}

fn one_line(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = collapsed.chars().count();
    if count <= DIAGNOSTIC_CHARS {
        collapsed
    } else {
        collapsed.chars().skip(count - DIAGNOSTIC_CHARS).collect()
    }
}

/// Hash requested artifacts that already exist on disk.
///
/// Both paths `None` is `DOCLI.USAGE`. A missing artifact is
/// `DOCLI.OUTPUT_NOT_FOUND` and lists every requested artifact.
///
/// # Errors
///
/// Returns a failure envelope for usage, missing artifacts, or read errors.
pub fn show(req: ShowRequest) -> Envelope<ShowResponse> {
    match show_inner(req) {
        Ok(data) => Envelope::success(data),
        Err(error) => Envelope::failure(error),
    }
}

fn show_inner(req: ShowRequest) -> Result<ShowResponse, ErrorBody> {
    if req.html_file.is_some() && (req.html_dir.is_some() || req.index_name.is_some()) {
        return Err(usage_problem(
            "--html-file cannot be combined with --html or --index-name".into(),
            "Choose one HTML input mode",
        ));
    }
    if req.html_dir.is_none() && req.html_file.is_none() && req.markdown.is_none() {
        return Err(ErrorBody::usage("Pass --html DIR and/or --markdown FILE"));
    }
    if req.index_name.is_some() && req.html_dir.is_none() {
        return Err(usage_problem(
            "--index-name requires --html".into(),
            "Pass --html DIR",
        ));
    }
    let index_name = req.index_name.as_deref().unwrap_or("index.html");
    validate_index_name(index_name)?;
    let mut requested = Vec::new();
    if let Some(dir) = &req.html_dir {
        requested.push(("html", dir.join(index_name)));
    }
    if let Some(path) = req.html_file {
        requested.push(("html-file", path));
    }
    if let Some(path) = req.markdown {
        requested.push(("markdown", path));
    }
    let details: Vec<_> = requested.iter().map(|(_, path)| serde_json::json!({"path": path.display().to_string(), "exists": path.exists()})).collect();
    let missing: Vec<_> = requested
        .iter()
        .filter(|(_, path)| !path.exists())
        .map(|(_, path)| path.display().to_string())
        .collect();
    if !missing.is_empty() {
        return Err(ErrorBody::output_not_found(details, &missing));
    }
    let mut artifacts = Vec::new();
    for (kind, path) in requested {
        if !path.exists() {
            return Err(ErrorBody::output_not_found(
                vec![serde_json::json!({"path":path.display().to_string(),"exists":false})],
                &[path.display().to_string()],
            ));
        }
        let bytes =
            std::fs::read(&path).map_err(|err| ErrorBody::io(err.to_string(), &path, None))?;
        if kind == "html" {
            let text = String::from_utf8_lossy(&bytes);
            if let Some(tail) = site_script_tail(&text) {
                let invalid = |cause: String| {
                    ErrorBody::io_with_action(
                        format!("invalid site manifest in {}", path.display()),
                        cause,
                        "Regenerate the index page",
                    )
                };
                let (json, _) = tail
                    .split_once("</script>")
                    .ok_or_else(|| invalid("unterminated docli-site block".into()))?;
                let value: serde_json::Value =
                    serde_json::from_str(json).map_err(|err| invalid(err.to_string()))?;
                let pages = value["pages"]
                    .as_array()
                    .ok_or_else(|| invalid("invalid docli-site pages".into()))?;
                let mut page_paths = Vec::new();
                for page in pages {
                    let file = page["file"]
                        .as_str()
                        .ok_or_else(|| invalid("invalid page filename".into()))?;
                    validate_index_name(file)
                        .map_err(|_| invalid(format!("invalid page filename: {file}")))?;
                    page_paths.push(path.parent().unwrap_or(Path::new(".")).join(file));
                }
                let mut details =
                    vec![serde_json::json!({"path": path.display().to_string(), "exists": true})];
                details.extend(page_paths.iter().map(|page| serde_json::json!({"path": page.display().to_string(), "exists": page.exists()})));
                let missing: Vec<String> = page_paths
                    .iter()
                    .filter(|page| !page.exists())
                    .map(|page| page.display().to_string())
                    .collect();
                if !missing.is_empty() {
                    return Err(ErrorBody::output_not_found(details, &missing));
                }
                artifacts.push(artifact("index", path.clone(), &bytes));
                for page_path in page_paths {
                    let page_bytes = std::fs::read(&page_path)
                        .map_err(|err| ErrorBody::io(err.to_string(), &page_path, None))?;
                    artifacts.push(artifact("html", page_path, &page_bytes));
                }
                continue;
            }
        }
        artifacts.push(artifact(
            if kind == "html-file" { "html" } else { kind },
            path,
            &bytes,
        ));
    }
    Ok(ShowResponse {
        operation: "show",
        artifacts,
    })
}

// Find the machine-readable script independently of attribute order or quoting.
fn site_script_tail(html: &str) -> Option<&str> {
    let mut rest = html;
    loop {
        let script = rest.find("<script");
        let comment = rest.find("<!--");
        if let Some(start) = comment {
            if script.is_none_or(|script| start < script) {
                let after = &rest[start + 4..];
                let end = after.find("-->")?;
                rest = &after[end + 3..];
                continue;
            }
        }
        let start = script?;
        let after = &rest[start + "<script".len()..];
        let end = after.find('>')?;
        let tag = &after[..end];
        let mut attrs = tag.trim();
        while !attrs.is_empty() {
            attrs = attrs.trim_start();
            let length = attrs
                .find(|c: char| c.is_ascii_whitespace() || c == '=')
                .unwrap_or(attrs.len());
            if length == 0 {
                attrs = &attrs[1..];
                continue;
            }
            let key = &attrs[..length];
            attrs = attrs[length..].trim_start();
            if !attrs.starts_with('=') {
                continue;
            }
            attrs = attrs[1..].trim_start();
            let (value, remainder) = if attrs.starts_with('"') || attrs.starts_with('\'') {
                let quote = attrs.chars().next()?;
                let value = &attrs[1..];
                let end = value.find(quote)?;
                (&value[..end], &value[end + 1..])
            } else {
                let end = attrs.find(char::is_whitespace).unwrap_or(attrs.len());
                (&attrs[..end], &attrs[end..])
            };
            if key.eq_ignore_ascii_case("id") && value == "docli-site" {
                return Some(&after[end + 1..]);
            }
            attrs = remainder;
        }
        let body = &after[end + 1..];
        rest = match body.find("</script>") {
            Some(close) => &body[close + "</script>".len()..],
            None => return None,
        };
    }
}

/// List embedded packs and any valid extra packs under [`install_root`].
///
/// Embedded order is [`BundledPackId::all`]: `default`, then `cli-doc`.
/// A missing install root is an empty extra list, not an error. Unreadable
/// install roots are `DOCLI.IO`. Extra directories that do not load are omitted
/// so one broken pack does not hide the others; [`templates_validate`] reports
/// that failure. An extra whose id is already bundled, or whose id
/// [`PackId::excluded_from_list`] reports (the `_skeleton` starter), is omitted.
///
/// # Errors
///
/// Returns a failure envelope when an embedded pack cannot load
/// (`DOCLI.INTERNAL`) or the install root exists but cannot be read (`DOCLI.IO`).
pub fn templates_list() -> Envelope<TemplatesListResponse> {
    let install_root = install_root();
    let mut templates = Vec::new();
    for id in BundledPackId::all() {
        let pack = match resolve_pack(&TemplateRef::bundled(id)) {
            Ok(pack) => pack,
            Err(err) => return Envelope::failure(pack_failure(err)),
        };
        templates.push(TemplateSummary {
            path: format!("embedded:{}", pack.manifest.id),
            id: pack.manifest.id,
            name: pack.manifest.name,
            version: pack.manifest.version,
        });
    }
    match installed_summaries(&install_root) {
        Ok(extras) => templates.extend(extras),
        Err(error) => return Envelope::failure(error),
    }
    Envelope::success(TemplatesListResponse {
        operation: "templates_list",
        install_root,
        templates,
    })
}

/// Show a bundled id, an installed extra id, or a pack directory.
///
/// A selector that contains a path separator, is absolute, or names an existing
/// path is loaded as a directory. Any other selector is a pack id: embedded
/// first, then `<install_root>/<id>`.
///
/// # Errors
///
/// Returns `DOCLI.TEMPLATE_INVALID` when the pack content does not compile,
/// `DOCLI.IO` when a directory cannot be read, `DOCLI.TEMPLATE_NOT_FOUND` for
/// an unknown pack id, and `DOCLI.INTERNAL` for a damaged embedded pack.
pub fn templates_show(template: TemplateRef) -> Envelope<TemplatesShowResponse> {
    let pack = match resolve_pack(&template) {
        Ok(pack) => pack,
        Err(err) => return Envelope::failure(pack_failure(err)),
    };
    let theme_schema = pack.manifest.theme_schema.clone();
    Envelope::success(TemplatesShowResponse {
        operation: "templates_show",
        id: pack.manifest.id.clone(),
        manifest: pack.manifest,
        theme_schema,
        example_generate_argv: EXAMPLE_GENERATE_ARGV,
    })
}

/// Load `path` as a pack directory and compile its templates.
///
/// # Errors
///
/// Returns `DOCLI.TEMPLATE_INVALID` when `template.toml` or a template does
/// not compile, and `DOCLI.IO` when a required file cannot be read.
pub fn templates_validate(path: &Path) -> Envelope<TemplatesValidateResponse> {
    match resolve_pack(&TemplateRef::dir(path)) {
        Ok(pack) => Envelope::success(TemplatesValidateResponse {
            operation: "templates_validate",
            id: pack.manifest.id,
            path: path.to_path_buf(),
            valid: true,
        }),
        Err(err) => Envelope::failure(pack_failure(err)),
    }
}

fn installed_summaries(root: &Path) -> Result<Vec<TemplateSummary>, ErrorBody> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let entries =
        std::fs::read_dir(root).map_err(|err| ErrorBody::io(err.to_string(), root, None))?;
    let mut extras = BTreeMap::new();
    for entry in entries {
        let entry = entry.map_err(|err| ErrorBody::io(err.to_string(), root, None))?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Ok(pack) = resolve_pack(&TemplateRef::dir(&path)) else {
            continue;
        };
        if !listed_extra(&pack.manifest.id) {
            continue;
        }
        extras
            .entry(pack.manifest.id.clone())
            .or_insert(TemplateSummary {
                id: pack.manifest.id,
                name: pack.manifest.name,
                version: pack.manifest.version,
                path: path.display().to_string(),
            });
    }
    Ok(extras.into_values().collect())
}

/// Resolve a `--template` selector to a bundled id, an installed extra id, or a directory.
///
/// A selector that contains a path separator, is absolute, or names an existing
/// path is a directory. Any other selector is a pack id: embedded first, then
/// `<install_root>/<id>`. An id that matches neither is `DOCLI.TEMPLATE_NOT_FOUND`.
///
/// # Errors
///
/// Returns [`ErrorBody`] with `DOCLI.TEMPLATE_NOT_FOUND` when `selector` is an
/// unknown pack id.
pub(crate) fn parse_template_selector(selector: &str) -> Result<TemplateRef, ErrorBody> {
    if selector_is_path(selector) {
        return Ok(TemplateRef::dir(selector));
    }
    let id = match PackId::new(selector) {
        Ok(id) => id,
        Err(_) => return Err(pack_failure(PackResolveError::unknown_id(selector))),
    };
    match TemplateRef::from_pack_id(&id) {
        Ok(bundled) => Ok(bundled),
        Err(not_bundled) => {
            let installed = install_root().join(id.as_str());
            if installed.is_dir() {
                Ok(TemplateRef::dir(installed))
            } else {
                Err(pack_failure(not_bundled))
            }
        }
    }
}

fn selector_is_path(selector: &str) -> bool {
    let path = Path::new(selector);
    path.is_absolute() || selector.contains('/') || selector.contains('\\') || path.exists()
}

fn pack_failure(err: PackResolveError) -> ErrorBody {
    let code = err.machine_code();
    match code {
        "DOCLI.TEMPLATE_INVALID" => {
            ErrorBody::template_invalid(err.cause(), err.suggested_action())
        }
        "DOCLI.TEMPLATE_NOT_FOUND" => {
            let template = err.not_bundled_id().unwrap_or("unknown");
            ErrorBody::template_not_found(template, err.suggested_action())
        }
        "DOCLI.IO" => {
            let path = err
                .failed_path()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| PathBuf::from("."));
            let cause = err.io_message().unwrap_or_else(|| err.cause());
            ErrorBody::io(cause, path, None)
        }
        _ => ErrorBody::internal_with_action(err.cause(), err.suggested_action()),
    }
}

fn render_generate_html(
    model: &CliModel,
    template: Option<&TemplateRef>,
    theme: Option<&ThemeMap>,
    context: &RenderContext,
) -> Result<String, ErrorBody> {
    if template.is_none()
        && theme.is_none()
        && !context.anchor_ids
        && context.links.is_empty()
        && context.up == RenderContext::default().up
    {
        return render::html::try_render(model).map_err(embedded_default_failure);
    }
    let template_ref = template
        .cloned()
        .unwrap_or_else(TemplateRef::bundled_default);
    let pack = resolve_pack(&template_ref).map_err(pack_failure)?;
    let empty_theme = ThemeMap::new();
    let theme = theme.unwrap_or(&empty_theme);
    render_pack(&pack, model, theme, context).map_err(map_render_failure)
}

fn embedded_default_failure(error: EmbeddedDefaultError) -> ErrorBody {
    debug_assert_eq!(error.code(), "DOCLI.INTERNAL");
    ErrorBody::internal_with_action(error.cause(), error.suggested_action())
}

/// Uses the pack origin recorded on [`RenderError`].
///
/// Directory packs are `DOCLI.TEMPLATE_INVALID`. Embedded packs stay
/// `DOCLI.INTERNAL`. Recovery text comes from [`RenderError::suggested_action`].
fn map_render_failure(err: RenderError) -> ErrorBody {
    if err.machine_code() == "DOCLI.TEMPLATE_INVALID" {
        ErrorBody::template_invalid(err.cause(), err.suggested_action())
    } else {
        ErrorBody::internal_with_action(err.cause(), err.suggested_action())
    }
}

/// Installed extras omit bundled ids and `_`-prefixed starters.
fn listed_extra(id: &PackId) -> bool {
    !id.excluded_from_list() && id.to_bundled().is_none()
}

/// Parse `--theme` JSON into a [`ThemeMap`].
///
/// # Errors
///
/// Returns [`ErrorBody`] with `DOCLI.INPUT_INVALID` when JSON is invalid, not an
/// object, or contains non-string values.
pub fn parse_theme_json(theme_json: &str) -> Result<ThemeMap, ErrorBody> {
    let value: serde_json::Value = match serde_json::from_str(theme_json) {
        Ok(value) => value,
        Err(err) => return Err(ErrorBody::theme_invalid(err.to_string())),
    };
    let Some(object) = value.as_object() else {
        return Err(ErrorBody::theme_invalid(
            "theme JSON must be an object of strings",
        ));
    };
    let mut theme = ThemeMap::new();
    for (key, value) in object {
        let Some(text) = value.as_str() else {
            return Err(ErrorBody::theme_invalid(format!(
                "theme key {key} must be a string"
            )));
        };
        theme.insert(key, text);
    }
    Ok(theme)
}

fn preview_output_dir() -> PathBuf {
    static NEXT_PREVIEW: AtomicU64 = AtomicU64::new(0);
    let seq = NEXT_PREVIEW.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "docli-preview-{}-{nanos}-{seq}",
        std::process::id()
    ))
}

fn read_input(input: &InputSource) -> Result<(String, String), ErrorBody> {
    match input {
        InputSource::Stdin => {
            let mut json = String::new();
            std::io::stdin()
                .read_to_string(&mut json)
                .map_err(|err| ErrorBody::io(err.to_string(), Path::new("stdin"), None))?;
            Ok(("stdin".to_owned(), json))
        }
        InputSource::DotnetProject(_) => {
            unreachable!("project input is materialized before reading")
        }
        InputSource::File(path) => {
            if !path.exists() {
                return Err(ErrorBody::input_not_found(path));
            }
            let json = std::fs::read_to_string(path)
                .map_err(|err| ErrorBody::io(err.to_string(), path, None))?;
            Ok((path.display().to_string(), json))
        }
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
    }
    std::fs::write(path, bytes).map_err(|err| err.to_string())
}

fn artifact(kind: &'static str, path: PathBuf, bytes: &[u8]) -> ArtifactReport {
    ArtifactReport {
        kind,
        path,
        bytes: bytes.len() as u64,
        sha256: sha256_hex(bytes),
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut acc, byte| {
            use std::fmt::Write;
            let _ = write!(acc, "{byte:02x}");
            acc
        })
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    #[test]
    fn non_utf8_artifact_serialization_returns_typed_error() {
        use std::os::unix::ffi::OsStringExt;
        let report = super::ArtifactReport {
            kind: "html",
            path: std::path::PathBuf::from(std::ffi::OsString::from_vec(vec![0xff])),
            bytes: 1,
            sha256: "hash".into(),
        };
        let err = super::serialize_artifacts(&[report]).unwrap_err();
        assert_eq!(err.code, crate::contract::ErrorCode::Internal);
        assert!(err.details["cause"]
            .as_str()
            .unwrap()
            .contains("failed to serialize written artifacts"));
    }

    #[test]
    fn missing_default_reference_stylesheet_boundary_is_typed_error() {
        let err = super::reference_base_shell("no media rule").unwrap_err();
        assert_eq!(err.code, crate::contract::ErrorCode::Internal);
        assert_eq!(
            err.details["cause"],
            "default reference stylesheet boundary missing"
        );
        let css = format!(
            "base{}tail",
            crate::render::reference_style::DEFAULT_MOBILE_BOUNDARY
        );
        assert_eq!(super::reference_base_shell(&css).unwrap(), "base");
    }
    #[test]
    fn warning_codes_match_serialized_wire_names() {
        use super::SchemaWarningCode::*;
        for code in [
            TableComment,
            ColumnComment,
            UnnamedConstraint,
            Definition,
            NoHistoryLabels,
        ] {
            assert_eq!(serde_json::to_value(code).unwrap(), code.as_str());
            assert!(!code.fix().is_empty());
        }
    }

    #[test]
    fn missing_schema_navigation_slot_is_a_hard_error() {
        let mut pages = vec![crate::render::schema::SchemaPage {
            path: "index.html".into(),
            html: "<main></main>".into(),
            kind: crate::render::schema::SchemaPageKind::Index,
        }];
        let err = super::add_error_navigation(&mut pages, true).unwrap_err();
        assert_eq!(err.code, crate::contract::ErrorCode::Internal);
        assert_eq!(err.details["cause"], "schema navigation slot missing");
    }
    #[test]
    fn missing_cli_header_slot_is_a_hard_error() {
        let err = super::add_reference_links("<main></main>".into(), true, false).unwrap_err();
        assert_eq!(err.code, crate::contract::ErrorCode::Internal);
        assert_eq!(err.details["cause"], "CLI header slot missing");
    }

    use super::*;
    use crate::contract::ErrorCode;
    use crate::schema::CliModel;
    use crate::templates::EMBEDDED_PACK_RECOVERY;

    #[test]
    fn schema_set_serialization_is_independent_of_absolute_input_root() {
        fn request(root: PathBuf) -> GenerateRequest {
            GenerateRequest {
                inputs: vec![],
                html_dir: None,
                html_file: None,
                up_href: None,
                up_label: None,
                no_up_link: false,
                preview: true,
                template: None,
                theme: None,
                markdown: None,
                index_name: None,
                index_title: None,
                no_index: false,
                cross_links: false,
                error_catalogs: vec![],
                error_overlays: vec![],
                error_catalog_dir: None,
                schema_dir: Some(root),
                schema_files: vec![],
                schema_membership: None,
                schema_history: Vec::new(),
                schema_label: None,
                strict_links: false,
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/schema/synthetic/sqlite.tbls.json");
        let roots = [temp.path().join("first"), temp.path().join("second")];
        for root in &roots {
            std::fs::create_dir_all(root.join("synthetic")).unwrap();
            std::fs::copy(&source, root.join("synthetic/sqlite.tbls.json")).unwrap();
        }
        let (first, _) = load_schema_inputs(&request(roots[0].clone())).unwrap();
        let (second, _) = load_schema_inputs(&request(roots[1].clone())).unwrap();
        let first_json = serde_json::to_string(&first).unwrap();
        let second_json = serde_json::to_string(&second).unwrap();
        assert_eq!(first_json, second_json);
        assert!(!first_json.contains(roots[0].to_str().unwrap()));
        assert!(!first_json.contains(roots[1].to_str().unwrap()));
    }

    #[test]
    fn output_identity_distinguishes_existing_parents_and_missing_depths() {
        let temp = tempfile::tempdir().unwrap();
        let a = temp.path().join("a");
        let b = temp.path().join("b");
        std::fs::create_dir(&a).unwrap();
        std::fs::create_dir(&b).unwrap();
        assert!(!same_output_path(&a.join("missing"), &b.join("missing")).unwrap());
        assert!(!same_output_path(&a.join("missing"), &a.join("missing/child")).unwrap());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("loop-b", temp.path().join("loop-a")).unwrap();
            std::os::unix::fs::symlink("loop-a", temp.path().join("loop-b")).unwrap();
            assert!(same_output_path(&temp.path().join("loop-a"), &a.join("out")).is_err());
        }
    }

    fn demo_model() -> CliModel {
        serde_json::from_str(r#"{"name":"demo"}"#).expect("model")
    }

    #[test]
    fn omitted_template_and_theme_renders_embedded_default() {
        let html = render_generate_html(&demo_model(), None, None, &RenderContext::default())
            .expect("render");
        assert!(html.contains("id=\"docli-default-pack\""));
    }

    #[test]
    fn omitted_template_failure_uses_embedded_recovery() {
        let body = embedded_default_failure(EmbeddedDefaultError::internal("broken pack"));
        assert_eq!(body.code, ErrorCode::Internal);
        assert_eq!(body.details["cause"], "broken pack");
        assert_eq!(body.suggested_action, EMBEDDED_PACK_RECOVERY);
        assert!(!body.suggested_action.contains("Report this cause"));
    }

    #[test]
    fn bundled_render_failure_is_internal() {
        let pack = resolve_pack(&TemplateRef::bundled_default()).expect("default");
        let body = map_render_failure(RenderError::from_pack(&pack, "missing value"));
        assert_eq!(body.code, ErrorCode::Internal);
        assert_eq!(body.suggested_action, EMBEDDED_PACK_RECOVERY);
        assert!(!body.suggested_action.contains("templates validate"));
        let cli_doc = resolve_pack(&TemplateRef::bundled(BundledPackId::CliDoc)).expect("cli-doc");
        let body = map_render_failure(RenderError::from_pack(&cli_doc, "missing value"));
        assert_eq!(body.code, ErrorCode::Internal);
        assert_eq!(body.suggested_action, EMBEDDED_PACK_RECOVERY);
    }

    #[test]
    fn directory_render_failure_is_template_invalid() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let dir = scratch.path();
        std::fs::write(
            dir.join("template.toml"),
            "id = \"custom\"\nname = \"custom\"\nversion = \"1\"\ndescription = \"custom\"\ntheme_schema = {}\n",
        )
        .expect("manifest");
        std::fs::write(dir.join("page.html.j2"), "{{ missing_render_value }}").expect("page");
        std::fs::write(dir.join("style.css.j2"), "body{}\n").expect("style");
        std::fs::write(dir.join("script.js"), "").expect("script");
        let template = TemplateRef::dir(dir);
        let err = render_generate_html(
            &demo_model(),
            Some(&template),
            None,
            &RenderContext::default(),
        )
        .expect_err("render");
        assert_eq!(err.code, ErrorCode::TemplateInvalid);
        assert!(err.suggested_action.contains("templates validate"));
        assert!(err.suggested_action.contains("custom"));
        assert!(!err.suggested_action.contains("embedded template pack"));
    }

    #[test]
    fn listed_extra_skips_starters_and_bundled_ids() {
        assert!(!listed_extra(&PackId::new("_skeleton").expect("starter")));
        assert!(!listed_extra(&PackId::new("default").expect("default")));
        assert!(!listed_extra(&PackId::new("cli-doc").expect("cli-doc")));
        assert!(listed_extra(&PackId::new("brand").expect("brand")));
    }

    #[test]
    fn preview_output_dirs_are_unique_per_call() {
        let mut handles = Vec::new();
        for _ in 0..8 {
            handles.push(std::thread::spawn(|| {
                (0..32).map(|_| preview_output_dir()).collect::<Vec<_>>()
            }));
        }
        let mut dirs = Vec::new();
        for handle in handles {
            dirs.extend(handle.join().expect("preview thread"));
        }
        let unique: std::collections::HashSet<_> = dirs.iter().cloned().collect();
        assert_eq!(unique.len(), dirs.len());
        let prefix = format!("docli-preview-{}-", std::process::id());
        for dir in &dirs {
            assert_eq!(dir.parent(), Some(std::env::temp_dir().as_path()));
            let name = dir
                .file_name()
                .and_then(|name| name.to_str())
                .expect("name");
            let rest = name
                .strip_prefix(&prefix)
                .unwrap_or_else(|| panic!("preview dir {name}"));
            let (nanos, seq) = rest
                .split_once('-')
                .unwrap_or_else(|| panic!("preview dir {name}"));
            assert!(nanos.chars().all(|ch| ch.is_ascii_digit()) && !nanos.is_empty());
            assert!(seq.chars().all(|ch| ch.is_ascii_digit()) && !seq.is_empty());
        }
    }

    #[test]
    fn export_stdout_errors_name_the_host_output() {
        let csproj = Path::new("sample.csproj");
        let empty = reject_export_stdout(csproj, " \n").expect_err("empty");
        assert_eq!(empty.code, ErrorCode::InputInvalid);
        assert_eq!(empty.message, "docli-dotnet project returned empty stdout");
        assert_eq!(empty.details["cause"], "export host stdout was empty");
        assert!(empty.suggested_action.contains("sample.csproj"));
        assert!(!empty.suggested_action.contains("Fix the model JSON"));
        assert!(!empty.message.contains("failed to read or write"));

        let bad = reject_export_stdout(csproj, "not-json").expect_err("bad json");
        assert_eq!(bad.code, ErrorCode::InputInvalid);
        assert_eq!(
            bad.message,
            "docli-dotnet project stdout is not CliModel JSON"
        );
        assert!(bad.details["cause"].as_str().unwrap().contains("expected"));

        let utf8 = export_stdout_error(
            csproj,
            "docli-dotnet project stdout was not UTF-8",
            "bad bytes".to_owned(),
        );
        assert_eq!(utf8.code, ErrorCode::InputInvalid);
        assert_eq!(utf8.message, "docli-dotnet project stdout was not UTF-8");

        reject_export_stdout(csproj, r#"{"name":"sample"}"#).expect("model json");

        let invalid_shape = reject_export_stdout(csproj, r#"{"name":"sample","sections":null}"#)
            .expect_err("invalid reserved shape");
        assert_eq!(invalid_shape.code, ErrorCode::InputInvalid);
        assert_eq!(invalid_shape.details["kind"], "invalid_shape");
        assert!(invalid_shape.suggested_action.contains("sample.csproj"));
        assert!(!invalid_shape
            .suggested_action
            .contains("docli-dotnet-project-"));

        let invalid_semantics = reject_export_stdout(
            csproj,
            r#"{"name":"sample","sections":{"environment":[{"name":""}]}}"#,
        )
        .expect_err("invalid reserved semantics");
        assert_eq!(invalid_semantics.details["kind"], "empty_field");
        assert!(invalid_semantics.suggested_action.contains("sample.csproj"));
    }

    #[test]
    fn subprocess_failures_name_docli_dotnet() {
        let csproj = Path::new("sample.csproj");
        let missing = missing_dotnet_tool(csproj, None);
        assert_eq!(missing.code, ErrorCode::Io);
        assert_eq!(missing.message, "docli-dotnet was not found");
        assert!(missing
            .suggested_action
            .contains("Install docli-dotnet on PATH"));
        assert!(!missing.suggested_action.contains("dotnet/Docli.sln"));
        assert!(missing.suggested_action.contains("sample.csproj"));
        assert!(!missing.message.contains("failed to read or write"));
        assert!(!missing.suggested_action.contains("fixing access"));

        let dll = Path::new("dotnet/src/Docli.Tool/bin/Release/net10.0/Docli.Tool.dll");
        let missing_dll = missing_dotnet_tool(csproj, Some(dll.to_path_buf()));
        assert!(missing_dll.details["cause"]
            .as_str()
            .unwrap()
            .contains("Docli.Tool.dll"));
        assert!(missing_dll.suggested_action.contains("dotnet build"));
        assert!(missing_dll.suggested_action.contains("dotnet/Docli.sln"));

        let exited = project_exit_error(csproj, 2, "build failed");
        assert_eq!(exited.code, ErrorCode::Io);
        assert_eq!(exited.message, "docli-dotnet project exited 2");
        assert_eq!(exited.details["cause"], "build failed");
        assert!(exited.suggested_action.contains("sample.csproj"));
        assert!(exited.details.get("outputs_written").is_none());

        let empty = project_exit_error(
            csproj,
            2,
            "docli-dotnet: empty export stdout: sample.csproj",
        );
        assert_eq!(empty.code, ErrorCode::InputInvalid);
        assert_eq!(empty.message, "docli-dotnet project returned empty stdout");
        let parsed = project_exit_error(
            csproj,
            2,
            "docli-dotnet: json parse failed: unexpected token",
        );
        assert_eq!(parsed.code, ErrorCode::InputInvalid);
        assert_eq!(
            parsed.message,
            "docli-dotnet project stdout is not CliModel JSON"
        );
        let other = project_exit_error(
            csproj,
            1,
            "docli-dotnet: json parse failed: unexpected token",
        );
        assert_eq!(other.code, ErrorCode::Io);

        let long = format!(
            "docli-dotnet: json parse failed: {} unexpected trailing",
            "x".repeat(DIAGNOSTIC_CHARS + 20)
        );
        let long_parse = project_exit_error(csproj, 2, &long);
        assert_eq!(long_parse.code, ErrorCode::InputInvalid);
        let cause = long_parse.details["cause"].as_str().unwrap();
        assert!(cause.contains("unexpected trailing"), "{cause}");
        assert!(!cause.contains("json parse failed"), "{cause}");
        assert!(cause.chars().count() <= DIAGNOSTIC_CHARS);

        let mut command = Command::new("dotnet");
        let started = start_failure(&command, std::io::Error::other("no such file"), csproj);
        assert_eq!(started.message, "failed to start dotnet");
        assert_eq!(started.code, ErrorCode::Io);
        command = Command::new("docli-dotnet");
        let started = start_failure(&command, std::io::Error::other("denied"), csproj);
        assert_eq!(started.message, "failed to start docli-dotnet");
    }

    #[test]
    fn diagnostic_tail_keeps_the_compiler_error() {
        let text = format!(
            "HEADLINE {} error CS1002: ; expected [/tmp/host.csproj]",
            "x".repeat(DIAGNOSTIC_CHARS + 50)
        );
        let tail = one_line(&text);
        assert!(tail.contains("error CS1002"), "{tail}");
        assert!(!tail.contains("HEADLINE"), "{tail}");
        assert!(tail.chars().count() <= DIAGNOSTIC_CHARS);
    }

    #[test]
    fn target_framework_rejects_path_separators_and_parent_segments() {
        let scratch = tempfile::tempdir().expect("temp dir");
        let csproj = scratch.path().join("Docli.Tool.csproj");
        std::fs::write(
            &csproj,
            "<Project><PropertyGroup><TargetFramework>net10.0</TargetFramework></PropertyGroup></Project>",
        )
        .expect("csproj");
        assert_eq!(tool_target_framework(&csproj).expect("tfm"), "net10.0");

        for tfm in [
            "../net10.0",
            "net10.0/extra",
            r"net10.0\extra",
            "net..10.0",
            "..",
        ] {
            std::fs::write(
                &csproj,
                format!(
                    "<Project><PropertyGroup><TargetFramework>{tfm}</TargetFramework></PropertyGroup></Project>"
                ),
            )
            .expect("csproj");
            let err = tool_target_framework(&csproj).expect_err(tfm);
            assert_eq!(err.code, ErrorCode::Io, "{tfm}");
            let cause = err.details["cause"].as_str().expect("cause");
            assert!(cause.contains("rejected TargetFramework"), "{tfm}: {cause}");
            assert!(
                cause.contains("path separator") && cause.contains("'..'"),
                "{tfm}: {cause}"
            );
            assert!(!cause.contains("Docli.Tool.dll"), "{tfm}: {cause}");
        }
    }

    #[test]
    fn dotnet_project_timeout_is_driven_by_controlled_wait() {
        use std::cell::Cell;

        struct NeverExits {
            events: Vec<&'static str>,
            stderr: Vec<u8>,
            polls: usize,
        }
        impl ProjectChildLike for NeverExits {
            fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
                self.polls += 1;
                assert!(self.polls <= 4, "deadline was not observed");
                self.events.push("try_wait");
                Ok(None)
            }
            fn kill_tree(&mut self) {
                self.events.push("kill_tree");
            }
            fn wait(&mut self) {
                self.events.push("wait");
            }
            fn collect(&mut self) -> (Vec<u8>, Vec<u8>) {
                self.events.push("collect");
                (Vec::new(), std::mem::take(&mut self.stderr))
            }
        }
        let banner = format!("HEADLINE {} error CS9999: hung", "x".repeat(1100));
        let mut child = NeverExits {
            events: Vec::new(),
            stderr: banner.into_bytes(),
            polls: 0,
        };
        let tick = Cell::new(0);
        let error = run_project_with(
            &mut child,
            Path::new("export-host.csproj"),
            Duration::from_secs(2),
            || {
                let seconds = tick.get();
                tick.set(seconds + 1);
                Duration::from_secs(seconds)
            },
            || {},
        )
        .unwrap_err();
        assert_eq!(
            child.events,
            ["try_wait", "try_wait", "kill_tree", "wait", "collect"]
        );
        let envelope: Envelope<()> = Envelope::failure(error);
        assert_eq!(envelope.exit_code(), 4);
        let json = serde_json::to_value(envelope).unwrap();
        assert_eq!(json["version"], "1");
        assert_eq!(json["ok"], false);
        assert_eq!(json["data"], serde_json::Value::Null);
        assert_eq!(json["error"]["kind"], "dependency");
        assert_eq!(json["error"]["code"], "DOCLI.IO");
        assert_eq!(
            json["error"]["message"],
            "docli-dotnet project timed out after 2s"
        );
        let cause = json["error"]["details"]["cause"].as_str().unwrap();
        assert!(cause.contains("error CS9999"));
        assert!(!cause.contains("HEADLINE"));
        assert!(json["error"]["details"].get("outputs_written").is_none());
        let action = json["error"]["suggested_action"].as_str().unwrap();
        assert!(action.contains("DOCLI_DOTNET_PROJECT_TIMEOUT_SECS"));
        assert!(action.contains("export-host.csproj"));
    }

    #[test]
    fn timeout_from_env_rejects_missing_and_out_of_range() {
        assert_eq!(timeout_from_env(None), DOTNET_PROJECT_TIMEOUT);
        assert_eq!(timeout_from_env(Some("0")), DOTNET_PROJECT_TIMEOUT);
        assert_eq!(timeout_from_env(Some("nope")), DOTNET_PROJECT_TIMEOUT);
        assert_eq!(timeout_from_env(Some("999999")), DOTNET_PROJECT_TIMEOUT);
        assert_eq!(timeout_from_env(Some(" 12 ")), Duration::from_secs(12));
    }

    #[test]
    fn repo_root_prefers_the_running_binary_checkout() {
        let root = std::env::temp_dir().join(format!(
            "docli-repo-root-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let exe_repo = root.join("exe-checkout");
        let cwd_repo = root.join("cwd-checkout");
        for repo in [&exe_repo, &cwd_repo] {
            std::fs::create_dir_all(repo.join("dotnet/src/Docli.Tool")).expect("dirs");
            std::fs::write(repo.join("Cargo.toml"), "[package]\nname = \"x\"\n").expect("toml");
            std::fs::write(
                repo.join("dotnet/src/Docli.Tool/Docli.Tool.csproj"),
                "<Project></Project>",
            )
            .expect("csproj");
        }
        let exe_bin = exe_repo.join("target/debug");
        std::fs::create_dir_all(&exe_bin).expect("bin");
        let found = repo_root_from(&[exe_bin, cwd_repo.clone()]).expect("repo");
        assert_eq!(found, exe_repo);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn path_probe_skips_non_executable_file() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!(
            "docli-path-probe-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let stale = root.join("stale");
        let real = root.join("real");
        std::fs::create_dir_all(&stale).expect("stale");
        std::fs::create_dir_all(&real).expect("real");
        let stale_bin = stale.join("docli-dotnet");
        let real_bin = real.join("docli-dotnet");
        std::fs::write(&stale_bin, "#!/bin/sh\nexit 9\n").expect("stale file");
        std::fs::write(&real_bin, "#!/bin/sh\nexit 0\n").expect("real file");
        let mut stale_mode = std::fs::metadata(&stale_bin).expect("meta").permissions();
        stale_mode.set_mode(0o644);
        std::fs::set_permissions(&stale_bin, stale_mode).expect("chmod stale");
        let mut real_mode = std::fs::metadata(&real_bin).expect("meta").permissions();
        real_mode.set_mode(0o755);
        std::fs::set_permissions(&real_bin, real_mode).expect("chmod real");

        let both = std::env::join_paths([&stale, &real]).expect("path");
        assert_eq!(
            executable_docli_dotnet_on_path(&both).expect("executable"),
            real_bin
        );
        let only_stale = std::env::join_paths([&stale]).expect("path");
        assert!(executable_docli_dotnet_on_path(&only_stale).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn selector_parses_pack_id_once() {
        let bundled = parse_template_selector("cli-doc").expect("cli-doc");
        assert_eq!(bundled, TemplateRef::bundled(BundledPackId::CliDoc));
        let missing = parse_template_selector("not-a-bundled-pack").expect_err("missing");
        assert_eq!(missing.code, ErrorCode::TemplateNotFound);
        let empty = parse_template_selector("").expect_err("empty");
        assert_eq!(empty.code, ErrorCode::TemplateNotFound);
    }
}
