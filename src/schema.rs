//! The language-neutral CLI model that `docli` consumes.
//!
//! This is the stable contract between any CLI framework adapter and the
//! `docli` renderer. It deliberately carries no framework-specific concepts:
//! clap's `possible_values` maps to [`OptionSpec::choices`], clap's
//! `value_names` to [`OptionSpec::value_name`], and clap's `num_args` to
//! [`OptionSpec::min_values`]/[`OptionSpec::max_values`].

use serde::{Deserialize, Serialize};

/// A validation failure in reserved model fields.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct ModelIssue {
    /// Root-to-command names identifying the invalid command.
    pub command_path: Vec<String>,
    /// Stable machine-readable issue category.
    pub kind: ModelIssueKind,
    /// Human-readable description naming the reserved key.
    pub message: String,
}

/// Stable kinds of reserved-section validation failures.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelIssueKind {
    EmptyField,
    DuplicateName,
    DuplicateCode,
    InvalidLink,
    InvalidShape,
}

fn model_issue(path: &[String], kind: ModelIssueKind, message: impl Into<String>) -> ModelIssue {
    ModelIssue {
        command_path: path.to_vec(),
        kind,
        message: message.into(),
    }
}

/// Check the JSON shape of reserved fields before typed model deserialization.
///
/// Values that cannot establish a command path are left to serde so existing
/// parse and model-type errors retain their `cause` handling.
pub fn validate_reserved_shapes(value: &serde_json::Value) -> Result<(), ModelIssue> {
    let Some(object) = value.as_object() else {
        return Ok(());
    };
    let Some(name) = object.get("name").and_then(serde_json::Value::as_str) else {
        return Ok(());
    };
    let path = vec![name.to_owned()];
    validate_reserved_shapes_at(object, &path)
}

fn validate_reserved_shapes_at(
    object: &serde_json::Map<String, serde_json::Value>,
    path: &[String],
) -> Result<(), ModelIssue> {
    if let Some(sections) = object.get("sections") {
        let Some(sections) = sections.as_object() else {
            return Err(model_issue(
                path,
                ModelIssueKind::InvalidShape,
                "sections must be an object",
            ));
        };
        for (field, item_shape) in [
            ("environment", ReservedItem::Environment),
            ("exit_codes", ReservedItem::ExitCode),
            ("error_codes", ReservedItem::ErrorCode),
        ] {
            let Some(items) = sections.get(field) else {
                continue;
            };
            let Some(items) = items.as_array() else {
                return Err(model_issue(
                    path,
                    ModelIssueKind::InvalidShape,
                    format!("sections.{field} must be an array"),
                ));
            };
            for (index, item) in items.iter().enumerate() {
                let Some(item) = item.as_object() else {
                    return Err(model_issue(
                        path,
                        ModelIssueKind::InvalidShape,
                        format!("sections.{field}[{index}] must be an object"),
                    ));
                };
                validate_reserved_item_shape(path, field, item_shape, item, index)?;
            }
        }
    }

    if let Some(links) = object.get("see_also") {
        let Some(links) = links.as_array() else {
            return Err(model_issue(
                path,
                ModelIssueKind::InvalidShape,
                "see_also must be an array",
            ));
        };
        for (index, value) in links.iter().enumerate() {
            let Some(item) = value.as_object() else {
                return Err(model_issue(
                    path,
                    ModelIssueKind::InvalidShape,
                    format!("see_also[{index}] must be an object"),
                ));
            };
            let prefix = format!("see_also[{index}]");
            if item.contains_key("resolved_href") {
                return Err(model_issue(
                    path,
                    ModelIssueKind::InvalidShape,
                    format!(
                        "{prefix}.resolved_href is reserved and cannot be supplied in see_also"
                    ),
                ));
            }
            for field in ["cli", "href", "label"] {
                if let Some(value) = item.get(field) {
                    if !value.is_null() && !value.is_string() {
                        return Err(model_issue(
                            path,
                            ModelIssueKind::InvalidShape,
                            format!("{prefix}.{field} must be a string or null"),
                        ));
                    }
                }
            }
            if let Some(command) = item.get("command") {
                let Some(command) = command.as_array() else {
                    return Err(model_issue(
                        path,
                        ModelIssueKind::InvalidShape,
                        format!("{prefix}.command must be an array of strings"),
                    ));
                };
                if command.iter().any(|part| !part.is_string()) {
                    return Err(model_issue(
                        path,
                        ModelIssueKind::InvalidShape,
                        format!("{prefix}.command must be an array of strings"),
                    ));
                }
            }
        }
    }

    if let Some(subcommands) = object
        .get("subcommands")
        .and_then(serde_json::Value::as_array)
    {
        for child in subcommands {
            let Some(child) = child.as_object() else {
                continue;
            };
            let Some(name) = child.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let mut child_path = path.to_vec();
            child_path.push(name.to_owned());
            validate_reserved_shapes_at(child, &child_path)?;
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum ReservedItem {
    Environment,
    ExitCode,
    ErrorCode,
}

fn validate_reserved_item_shape(
    path: &[String],
    field: &str,
    kind: ReservedItem,
    item: &serde_json::Map<String, serde_json::Value>,
    index: usize,
) -> Result<(), ModelIssue> {
    let prefix = format!("sections.{field}[{index}]");
    let string_field = |name: &str, required: bool| -> Result<(), ModelIssue> {
        match item.get(name) {
            Some(value) if value.is_string() => Ok(()),
            None if !required => Ok(()),
            _ => Err(model_issue(
                path,
                ModelIssueKind::InvalidShape,
                if required {
                    format!("{prefix}.{name} is required and must be a string")
                } else {
                    format!("{prefix}.{name} must be a string")
                },
            )),
        }
    };
    let nullable_integer_field = |name: &str| -> Result<(), ModelIssue> {
        match item.get(name) {
            Some(value)
                if value.is_null()
                    || value.as_i64().and_then(|n| i32::try_from(n).ok()).is_some() =>
            {
                Ok(())
            }
            None => Ok(()),
            _ => Err(model_issue(
                path,
                ModelIssueKind::InvalidShape,
                format!("{prefix}.{name} must be an integer or null"),
            )),
        }
    };

    match kind {
        ReservedItem::Environment => {
            string_field("name", true)?;
            string_field("description", false)?;
            match item.get("option") {
                Some(value) if value.is_null() || value.is_string() => {}
                None => {}
                _ => {
                    return Err(model_issue(
                        path,
                        ModelIssueKind::InvalidShape,
                        format!("{prefix}.option must be a string or null"),
                    ));
                }
            }
        }
        ReservedItem::ExitCode => {
            match item.get("code") {
                Some(value) if value.as_i64().and_then(|n| i32::try_from(n).ok()).is_some() => {}
                _ => {
                    return Err(model_issue(
                        path,
                        ModelIssueKind::InvalidShape,
                        format!("{prefix}.code must be an integer"),
                    ));
                }
            }
            string_field("meaning", true)?;
        }
        ReservedItem::ErrorCode => {
            string_field("code", true)?;
            string_field("meaning", true)?;
            nullable_integer_field("exit_code")?;
        }
    }
    Ok(())
}

/// A command (or subcommand) in a CLI's command tree.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct CliModel {
    /// Command name (leaf, not the full path).
    pub name: String,
    /// Version string, when the CLI reports one.
    #[serde(default)]
    pub version: Option<String>,
    /// Short one-line description.
    #[serde(default)]
    pub description: String,
    /// Long description; falls back to `description` when empty.
    #[serde(default)]
    pub long_description: String,
    /// Trailing help / epilogue notes.
    #[serde(default)]
    pub epilogue: String,
    /// Full usage line(s), e.g. `demo [OPTIONS] <COMMAND>`.
    #[serde(default)]
    pub usage: String,
    /// Flags and options (things with a `--long` and/or `-s` short form).
    #[serde(default)]
    pub options: Vec<OptionSpec>,
    /// Positional arguments.
    #[serde(default)]
    pub arguments: Vec<ArgumentSpec>,
    /// Nested subcommands.
    #[serde(default)]
    pub subcommands: Vec<CliModel>,
    /// Fixed tables and environment variables associated with this command.
    #[serde(default)]
    pub sections: Sections,
    /// Links to related commands and external documentation.
    #[serde(default)]
    pub see_also: Vec<SeeAlso>,
    /// Merged error catalog entries accompanying this CLI reference.
    #[serde(default)]
    pub error_catalog: Vec<ErrorCodeSpec>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl CliModel {
    /// Validate reserved sections and see-also links for semantic errors.
    pub fn validate(&self) -> Result<(), ModelIssue> {
        let mut path = vec![self.name.clone()];
        self.validate_at(&mut path)
    }

    fn validate_at(&self, path: &mut Vec<String>) -> Result<(), ModelIssue> {
        let mut environment_names = std::collections::HashSet::new();
        for item in &self.sections.environment {
            if item.name.is_empty() {
                return Err(model_issue(
                    path,
                    ModelIssueKind::EmptyField,
                    "sections.environment[].name must not be empty",
                ));
            }
            if !environment_names.insert(item.name.as_str()) {
                return Err(model_issue(
                    path,
                    ModelIssueKind::DuplicateName,
                    format!("sections.environment has duplicate name {:?}", item.name),
                ));
            }
        }

        let mut exit_codes = std::collections::HashSet::new();
        for item in &self.sections.exit_codes {
            if item.meaning.is_empty() {
                return Err(model_issue(
                    path,
                    ModelIssueKind::EmptyField,
                    "sections.exit_codes[].meaning must not be empty",
                ));
            }
            if !exit_codes.insert(item.code) {
                return Err(model_issue(
                    path,
                    ModelIssueKind::DuplicateCode,
                    format!("sections.exit_codes has duplicate code {}", item.code),
                ));
            }
        }

        let mut error_codes = std::collections::HashSet::new();
        for item in &self.sections.error_codes {
            if item.code.is_empty() {
                return Err(model_issue(
                    path,
                    ModelIssueKind::EmptyField,
                    "sections.error_codes[].code must not be empty",
                ));
            }
            if item.meaning.is_empty() {
                return Err(model_issue(
                    path,
                    ModelIssueKind::EmptyField,
                    "sections.error_codes[].meaning must not be empty",
                ));
            }
            if !error_codes.insert(item.code.as_str()) {
                return Err(model_issue(
                    path,
                    ModelIssueKind::DuplicateCode,
                    format!("sections.error_codes has duplicate code {:?}", item.code),
                ));
            }
        }

        for item in &self.see_also {
            let has_local_target = item.cli.is_some() || !item.command.is_empty();
            let invalid = match item.href.as_deref() {
                Some(href) => has_local_target || !is_http_url(href),
                None => !has_local_target,
            };
            if invalid {
                return Err(model_issue(
                    path,
                    ModelIssueKind::InvalidLink,
                    "see_also entries need either an http(s) href or a local cli/command target, but not both",
                ));
            }
        }

        for subcommand in &self.subcommands {
            path.push(subcommand.name.clone());
            subcommand.validate_at(path)?;
            path.pop();
        }
        Ok(())
    }

    /// Set the documented process exit codes for this command.
    pub fn with_exit_codes(mut self, codes: Vec<ExitCode>) -> Self {
        self.sections.exit_codes = codes;
        self
    }

    /// Set the documented error codes for this command.
    pub fn with_error_codes(mut self, codes: Vec<ErrorCodeSpec>) -> Self {
        self.sections.error_codes = codes;
        self
    }
}

fn is_http_url(href: &str) -> bool {
    if href
        .chars()
        .any(|ch| ch.is_ascii_control() || ch.is_whitespace())
    {
        return false;
    }
    let lower = href.to_ascii_lowercase();
    let Some(rest) = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty() && !authority.starts_with(':')
}

/// Fixed auxiliary tables for one command.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct Sections {
    /// Environment variables read by this command.
    #[serde(default)]
    pub environment: Vec<EnvVar>,
    /// Process exit codes returned by this command.
    #[serde(default)]
    pub exit_codes: Vec<ExitCode>,
    /// Structured error codes returned by this command.
    #[serde(default)]
    pub error_codes: Vec<ErrorCodeSpec>,
    /// Unknown section keys preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A reference to another command or an external documentation URL.
#[derive(Debug, Clone, Default, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct SeeAlso {
    /// CLI root name, when a local command path is supplied.
    #[serde(default)]
    pub cli: Option<String>,
    /// Command names below the CLI root. Empty and omitted both select the root.
    #[serde(default)]
    pub command: Vec<String>,
    /// External HTTP(S) URL.
    #[serde(default)]
    pub href: Option<String>,
    /// Display label; defaults to the target path or URL.
    #[serde(default)]
    pub label: Option<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// An environment variable consumed by a command.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct EnvVar {
    /// Environment variable name.
    pub name: String,
    /// What the variable configures.
    #[serde(default)]
    pub description: String,
    /// The option or positional argument the variable supplies.
    #[serde(default)]
    pub option: Option<String>,
    /// Unknown item keys preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A process exit code and its meaning.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct ExitCode {
    /// Numeric process exit code.
    pub code: i32,
    /// Human-readable meaning.
    pub meaning: String,
    /// Unknown item keys preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A structured application error code and its meaning.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct ErrorCodeSpec {
    /// Stable structured error code.
    pub code: String,
    /// Human-readable meaning.
    pub meaning: String,
    /// Associated process exit code, when specified.
    #[serde(default)]
    pub exit_code: Option<i32>,
    /// Owning crate for a catalog entry.
    #[serde(rename = "crate", default, skip_serializing_if = "Option::is_none")]
    pub crate_name: Option<String>,
    /// Source module for a catalog entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    /// Error class for a catalog entry.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Optional description of the error class.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_description: Option<String>,
    /// Raw class metadata, including producer extension keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_metadata: Option<serde_json::Value>,
    /// Severity badge value from the catalog.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub severity: Option<String>,
    /// Suggested recovery hint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
    /// Long-form Markdown documentation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Optional catalog introduction version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// Optional deprecation note.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deprecated: Option<String>,
    /// Python exception class from an adapter overlay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub python_exception: Option<String>,
    /// Whether an adapter's exit status varies by command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code_varies_by_command: Option<bool>,
    /// Placeholder metadata for the message template.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub placeholders: Vec<ErrorCodePlaceholder>,
    /// Alternative messages for rows sharing this wire code.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_messages: Vec<String>,
    /// Raw alternative catalog rows, retaining all source fields.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alternative_rows: Vec<serde_json::Value>,
    /// Adapter-specific extension values preserved from overlays.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub overlay_metadata: std::collections::BTreeMap<String, serde_json::Value>,
    /// Unknown catalog-level producer keys.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalog_metadata: Option<serde_json::Value>,
    /// Source `shares_wire` marker, when catalog-derived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shares_wire: Option<bool>,
    /// Unknown item keys preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// Placeholder used by a catalog error message.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct ErrorCodePlaceholder {
    /// Placeholder name without braces.
    pub name: String,
    /// Optional placeholder type metadata.
    #[serde(rename = "type", default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// Optional placeholder description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Unknown placeholder keys preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A flag or option (e.g. `--output <PATH>`, `-v`).
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct OptionSpec {
    /// Canonical identifier (e.g. `output`, `verbose`).
    pub name: String,
    /// Long form, with dashes (e.g. `--output`).
    #[serde(default)]
    pub long: Option<String>,
    /// Short form, with dash (e.g. `-v`).
    #[serde(default)]
    pub short: Option<String>,
    /// Short help text.
    #[serde(default)]
    pub help: String,
    /// Long help text; falls back to `help` when empty.
    #[serde(default)]
    pub long_help: String,
    /// Value placeholder (e.g. `PATH`), when the option takes a value.
    #[serde(default)]
    pub value_name: Option<String>,
    #[serde(default)]
    pub required: bool,
    /// Default value as a string, when present.
    #[serde(default)]
    pub default_value: Option<String>,
    /// Allowed values, when the option is constrained.
    #[serde(default)]
    pub choices: Vec<String>,
    /// Minimum number of values this option consumes.
    #[serde(default)]
    pub min_values: Option<usize>,
    /// Maximum number of values this option consumes.
    #[serde(default)]
    pub max_values: Option<usize>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

/// A positional argument.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct ArgumentSpec {
    pub name: String,
    #[serde(default)]
    pub help: String,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub default_value: Option<String>,
    #[serde(default)]
    pub choices: Vec<String>,
    /// Unknown fields preserved for forward compatibility.
    #[serde(flatten, default)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

#[cfg(test)]
mod validation_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reserved_section_shape_matrix_rejects_bad_shapes() {
        let invalid_values = [
            (json!({"name":"app","sections":null}), "sections"),
            (
                json!({"name":"app","sections":{"environment":{}}}),
                "sections.environment",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":{}}}),
                "sections.exit_codes",
            ),
            (
                json!({"name":"app","sections":{"error_codes":{}}}),
                "sections.error_codes",
            ),
            (
                json!({"name":"app","sections":{"environment":[null]}}),
                "sections.environment[0]",
            ),
            (
                json!({"name":"app","sections":{"environment":[{}]}}),
                "sections.environment[0].name",
            ),
            (
                json!({"name":"app","sections":{"environment":[{"name":1}]}}),
                "sections.environment[0].name",
            ),
            (
                json!({"name":"app","sections":{"environment":[{"name":"A","description":null}]}}),
                "sections.environment[0].description",
            ),
            (
                json!({"name":"app","sections":{"environment":[{"name":"A","option":1}]}}),
                "sections.environment[0].option",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[false]}}),
                "sections.exit_codes[0]",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"meaning":"ok"}]}}),
                "sections.exit_codes[0].code",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":1.5,"meaning":"ok"}]}}),
                "sections.exit_codes[0].code",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":3000000000_i64,"meaning":"too large"}]}}),
                "sections.exit_codes[0].code",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":0}]}}),
                "sections.exit_codes[0].meaning",
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":0,"meaning":false}]}}),
                "sections.exit_codes[0].meaning",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[7]}}),
                "sections.error_codes[0]",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"meaning":"bad"}]}}),
                "sections.error_codes[0].code",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":7,"meaning":"bad"}]}}),
                "sections.error_codes[0].code",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"E","meaning":null}]}}),
                "sections.error_codes[0].meaning",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"E","meaning":"bad","exit_code":"2"}]}}),
                "sections.error_codes[0].exit_code",
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"E","meaning":"bad","exit_code":3000000000_i64}]}}),
                "sections.error_codes[0].exit_code",
            ),
        ];

        for (value, expected_key) in invalid_values {
            let issue = validate_reserved_shapes(&value).expect_err("reserved shape is invalid");
            assert_eq!(issue.command_path, ["app"]);
            assert_eq!(issue.kind, ModelIssueKind::InvalidShape);
            assert!(
                issue.message.contains(expected_key),
                "expected {expected_key} in {}",
                issue.message
            );
        }

        let invalid_see_also = [
            (json!({"name":"app","see_also":null}), "see_also"),
            (json!({"name":"app","see_also":{}}), "see_also"),
            (json!({"name":"app","see_also":[null]}), "see_also[0]"),
            (
                json!({"name":"app","see_also":[{"resolved_href":"#app"}]}),
                "see_also[0].resolved_href",
            ),
            (
                json!({"name":"app","see_also":[{"command":[1]}]}),
                "see_also[0].command",
            ),
            (
                json!({"name":"app","see_also":[{"href":1}]}),
                "see_also[0].href",
            ),
        ];
        for (value, expected_key) in invalid_see_also {
            let issue = validate_reserved_shapes(&value).expect_err("see_also shape is invalid");
            assert_eq!(issue.command_path, ["app"]);
            assert_eq!(issue.kind, ModelIssueKind::InvalidShape);
            assert!(
                issue.message.contains(expected_key),
                "expected {expected_key} in {}",
                issue.message
            );
        }
    }

    #[test]
    fn reserved_shape_walk_reaches_children_of_empty_named_commands() {
        let value = json!({"name":"","subcommands":[{"name":"child","sections":null}]});
        let issue = validate_reserved_shapes(&value).expect_err("nested shape is invalid");
        assert_eq!(issue.command_path, ["", "child"]);
        assert_eq!(issue.kind, ModelIssueKind::InvalidShape);
    }

    #[test]
    fn reserved_shape_walk_reports_empty_named_child_path() {
        let value = json!({"name":"a","subcommands":[{"name":"","sections":null}]});
        let issue = validate_reserved_shapes(&value).expect_err("child shape is invalid");
        assert_eq!(issue.command_path, ["a", ""]);
        assert_eq!(issue.kind, ModelIssueKind::InvalidShape);
    }

    #[test]
    fn section_semantic_matrix_rejects_empty_and_duplicate_values() {
        let invalid_values = [
            (
                json!({"name":"app","sections":{"environment":[{"name":""}]}}),
                ModelIssueKind::EmptyField,
            ),
            (
                json!({"name":"app","sections":{"environment":[{"name":"A"},{"name":"A"}]}}),
                ModelIssueKind::DuplicateName,
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":0,"meaning":""}]}}),
                ModelIssueKind::EmptyField,
            ),
            (
                json!({"name":"app","sections":{"exit_codes":[{"code":0,"meaning":"ok"},{"code":0,"meaning":"again"}]}}),
                ModelIssueKind::DuplicateCode,
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"","meaning":"bad"}]}}),
                ModelIssueKind::EmptyField,
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"E","meaning":""}]}}),
                ModelIssueKind::EmptyField,
            ),
            (
                json!({"name":"app","sections":{"error_codes":[{"code":"E","meaning":"bad"},{"code":"E","meaning":"again"}]}}),
                ModelIssueKind::DuplicateCode,
            ),
        ];

        for (value, expected_kind) in invalid_values {
            validate_reserved_shapes(&value).expect("shape is valid");
            let model: CliModel = serde_json::from_value(value).expect("typed model");
            let issue = model.validate().expect_err("section semantics are invalid");
            assert_eq!(issue.command_path, ["app"]);
            assert_eq!(issue.kind, expected_kind);
            assert!(issue.message.contains("sections"), "{}", issue.message);
        }
    }

    #[test]
    fn see_also_semantic_invalid_names_key() {
        let invalid = [
            json!({"name":"app","see_also":[{}]}),
            json!({"name":"app","see_also":[{"href":"javascript:alert(1)"}]}),
            json!({"name":"app","see_also":[{"href":"https://example.test","cli":"app"}]}),
            json!({"name":"app","see_also":[{"href":"https://example.test","command":["run"]}]}),
            json!({"name":"app","see_also":[{"href":"https:///missing-host"}]}),
        ];
        for value in invalid {
            validate_reserved_shapes(&value).expect("link shape is valid");
            let model: CliModel = serde_json::from_value(value).expect("typed model");
            let issue = model.validate().expect_err("link semantics are invalid");
            assert_eq!(issue.command_path, ["app"]);
            assert_eq!(issue.kind, ModelIssueKind::InvalidLink);
            assert!(issue.message.contains("see_also"), "{}", issue.message);
        }

        for value in [
            json!({"name":"app","see_also":[{"href":"https://example.test/guide"}]}),
            json!({"name":"app","see_also":[{"cli":"app","command":["run"]}]}),
            json!({"name":"app","see_also":[{"cli":"app"}]}),
            json!({"name":"app","see_also":[{"command":["run"]}]}),
        ] {
            validate_reserved_shapes(&value).expect("link shape is valid");
            serde_json::from_value::<CliModel>(value)
                .expect("typed model")
                .validate()
                .expect("link semantics are valid");
        }
    }
}
