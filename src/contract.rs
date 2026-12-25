//! Version `"1"` JSON envelope, error bodies, and process exit codes.
//!
//! Success and failure share one shape. `data` and `error` always serialize,
//! including as JSON `null`. Callers branch on `ok` and `error.code`.

use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::schema::{CliModel, ErrorCodeSpec, ExitCode};

/// Process exit code for a successful command.
pub const EXIT_SUCCESS: i32 = 0;
/// Process exit code for validation failures (`DOCLI.USAGE`, `DOCLI.INPUT_INVALID`, `DOCLI.TEMPLATE_INVALID`).
pub const EXIT_VALIDATION: i32 = 2;
/// Process exit code for missing paths (`DOCLI.INPUT_NOT_FOUND`, `DOCLI.OUTPUT_NOT_FOUND`, `DOCLI.TEMPLATE_NOT_FOUND`).
pub const EXIT_NOT_FOUND: i32 = 3;
/// Process exit code for I/O dependency failures (`DOCLI.IO`).
pub const EXIT_DEPENDENCY: i32 = 4;
/// Process exit code for unexpected failures (`DOCLI.INTERNAL`).
pub const EXIT_INTERNAL: i32 = 1;

/// Stable process exit codes and their meanings in generated CLI documentation.
pub const EXIT_CODES: &[(i32, &str)] = &[
    (0, "success"),
    (1, "unexpected internal failure"),
    (2, "invalid command, flags, or model"),
    (3, "requested path was not found"),
    (4, "I/O dependency failed"),
];

/// Requirements document linked from template-pack errors.
const REQUIREMENTS_DOCS: &str =
    "https://github.com/randlee/docli/blob/develop/docs/requirements.md";

/// Version `"1"` success or failure wrapper.
#[derive(Debug, Serialize)]
pub struct Envelope<T> {
    /// Envelope schema version. Always `"1"`.
    pub version: &'static str,
    /// Whether the operation succeeded.
    pub ok: bool,
    /// Response body on success; JSON `null` on failure.
    pub data: Option<T>,
    /// Error body on failure; JSON `null` on success.
    pub error: Option<ErrorBody>,
}

impl<T> Envelope<T> {
    /// Build a success envelope with `error` serialized as `null`.
    pub fn success(data: T) -> Self {
        Self {
            version: "1",
            ok: true,
            data: Some(data),
            error: None,
        }
    }

    /// Build a failure envelope with `data` serialized as `null`.
    pub fn failure(error: ErrorBody) -> Self {
        Self {
            version: "1",
            ok: false,
            data: None,
            error: Some(error),
        }
    }

    /// Process exit code that matches this envelope.
    pub fn exit_code(&self) -> i32 {
        match &self.error {
            None => EXIT_SUCCESS,
            Some(error) => error.code.exit_code(),
        }
    }
}

/// Stable error category used by automation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ErrorKind {
    /// Caller supplied an invalid command, flag, or model.
    Validation,
    /// A requested path does not exist.
    NotFound,
    /// An external I/O dependency failed.
    Dependency,
    /// An unexpected failure.
    Internal,
}

macro_rules! declare_error_codes {
    ($( $variant:ident, $wire:literal, $meaning:literal, $kind:ident, $exit:ident; )+) => {
        /// Stable machine-readable error code.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[non_exhaustive]
        pub enum ErrorCode { $(#[serde(rename = $wire)] $variant,)+ }

        impl ErrorCode {
            /// All contract codes in declaration order.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            /// Stable serialized code string.
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire,)+ }
            }

            /// Human-readable meaning included in generated CLI documentation.
            pub const fn meaning(self) -> &'static str {
                match self { $(Self::$variant => $meaning,)+ }
            }

            /// Error category used by the versioned error envelope.
            pub const fn kind(self) -> ErrorKind {
                match self { $(Self::$variant => ErrorKind::$kind,)+ }
            }

            /// Process exit code for this error code.
            pub const fn exit_code(self) -> i32 {
                match self { $(Self::$variant => $exit,)+ }
            }
        }
    };
}

declare_error_codes! {
    Usage, "DOCLI.USAGE", "unknown command or invalid flags", Validation, EXIT_VALIDATION;
    InputInvalid, "DOCLI.INPUT_INVALID", "model JSON or committed catalog, overlay, or schema input is missing, empty, or invalid", Validation, EXIT_VALIDATION;
    InputNotFound, "DOCLI.INPUT_NOT_FOUND", "the --input path does not exist", NotFound, EXIT_NOT_FOUND;
    OutputNotFound, "DOCLI.OUTPUT_NOT_FOUND", "a requested output artifact does not exist", NotFound, EXIT_NOT_FOUND;
    Io, "DOCLI.IO", "reading or writing a file or external dependency failed", Dependency, EXIT_DEPENDENCY;
    TemplateInvalid, "DOCLI.TEMPLATE_INVALID", "a template pack manifest or template is invalid", Validation, EXIT_VALIDATION;
    TemplateNotFound, "DOCLI.TEMPLATE_NOT_FOUND", "the requested template pack is not installed", NotFound, EXIT_NOT_FOUND;
    DiffGateFailed, "DOCLI.DIFF_GATE_FAILED", "schema diff failed the requested compatibility gate", Validation, EXIT_VALIDATION;
    Internal, "DOCLI.INTERNAL", "an unexpected internal failure occurred", Internal, EXIT_INTERNAL;
}

/// Populate the built-in `docli` model from the executable contract tables.
/// Other command models are left untouched, including during consumer fixtures.
pub fn enrich_docli_model(model: &mut CliModel) {
    if model.name != "docli" {
        return;
    }
    model.sections.exit_codes = EXIT_CODES
        .iter()
        .map(|(code, meaning)| ExitCode {
            code: *code,
            meaning: (*meaning).to_owned(),
            extra: serde_json::Map::new(),
        })
        .collect();
    model.sections.error_codes = ErrorCode::ALL
        .iter()
        .map(|code| ErrorCodeSpec {
            code: code.as_str().to_owned(),
            meaning: code.meaning().to_owned(),
            exit_code: Some(code.exit_code()),
            crate_name: None,
            module: None,
            class: None,
            class_description: None,
            class_metadata: None,
            severity: None,
            hint: None,
            description: None,
            since: None,
            deprecated: None,
            python_exception: None,
            exit_code_varies_by_command: None,
            placeholders: Vec::new(),
            alternative_messages: Vec::new(),
            alternative_rows: Vec::new(),
            overlay_metadata: std::collections::BTreeMap::new(),
            catalog_metadata: None,
            shares_wire: None,
            extra: serde_json::Map::new(),
        })
        .collect();
}

/// Enrich and pretty-serialize a CLI model using the dump binary's JSON path.
pub fn serialize_docli_model(mut model: CliModel) -> Result<String, serde_json::Error> {
    enrich_docli_model(&mut model);
    serde_json::to_string_pretty(&model)
}

/// Failure object carried in [`Envelope::error`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Error category.
    pub kind: ErrorKind,
    /// Stable `DOCLI.*` code.
    pub code: ErrorCode,
    /// One-sentence description of what happened.
    pub message: String,
    /// Code-specific object. Shape is fixed per code.
    pub details: serde_json::Value,
    /// One recovery sentence.
    pub suggested_action: String,
    /// Documentation URL, or JSON `null` when none applies.
    pub docs: Option<String>,
}

impl std::error::Error for ErrorBody {}

impl Display for ErrorBody {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code_name(), self.message)?;
        write!(f, "\n{}", self.suggested_action)?;
        if let Some(cause) = self
            .details
            .get("cause")
            .and_then(serde_json::Value::as_str)
        {
            write!(f, "\n{cause}")?;
        }
        if let Some(message) = self
            .details
            .get("message")
            .and_then(serde_json::Value::as_str)
        {
            write!(f, "\n{message}")?;
        }
        if let Some(docs) = &self.docs {
            write!(f, "\n{docs}")?;
        }
        Ok(())
    }
}

impl ErrorBody {
    fn code_name(&self) -> &'static str {
        self.code.as_str()
    }

    /// Usage failure. `details.cause` mirrors `suggested_action` for JSON consumers.
    pub fn usage(suggested_action: impl Into<String>) -> Self {
        let suggested_action = suggested_action.into();
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::Usage,
            message: "unknown command or invalid flags".to_owned(),
            details: serde_json::json!({ "cause": suggested_action }),
            suggested_action,
            docs: None,
        }
    }

    /// Invalid model JSON. `cause` becomes `details.cause` when present.
    pub fn input_invalid(input: &str, cause: Option<&str>) -> Self {
        let details = match cause {
            Some(cause) => serde_json::json!({ "cause": cause }),
            None => serde_json::json!({}),
        };
        let suggested_action = match cause {
            Some(cause) => format!("Fix the model JSON at {input}: {cause}"),
            None => format!("Fix the model JSON at {input}"),
        };
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "model JSON is missing, empty, or does not match known field types".to_owned(),
            details,
            suggested_action,
            docs: None,
        }
    }

    /// Invalid committed input with the shared file/key/detail contract.
    pub fn committed_input_invalid(file: &str, key: &str, detail: &str) -> Self {
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "committed input is invalid".to_owned(),
            details: serde_json::json!({"cause": detail, "file": file, "key": key, "detail": detail}),
            suggested_action: format!(
                "Fix {file}{}: {detail}",
                if key.is_empty() {
                    String::new()
                } else {
                    format!(" at {key}")
                }
            ),
            docs: None,
        }
    }

    /// Strict link resolution failed before output was written.
    pub fn unresolved_links(links: serde_json::Value) -> Self {
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "model contains unresolved links".into(),
            details: serde_json::json!({"unresolved_links": links}),
            suggested_action: "Correct the link targets or omit --strict-links".into(),
            docs: None,
        }
    }

    /// Invalid model reserved fields, with a typed validation issue.
    pub fn input_invalid_model_issue(input: &str, issue: &crate::schema::ModelIssue) -> Self {
        Self::input_invalid_model_issue_with_action(issue, format!("Fix the model at {input}"))
    }

    /// Invalid reserved fields with a caller-specific recovery action.
    pub fn input_invalid_model_issue_with_action(
        issue: &crate::schema::ModelIssue,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "model contains invalid reserved fields".to_owned(),
            details: serde_json::json!({
                "command_path": issue.command_path,
                "kind": issue.kind,
                "message": issue.message,
            }),
            suggested_action: suggested_action.into(),
            docs: None,
        }
    }

    /// Invalid input with an explicit message. The code stays `DOCLI.INPUT_INVALID`.
    ///
    /// `details` is `{ "cause" }`. Use this when the model-JSON sentence would
    /// name the wrong artifact, such as empty or non-`CliModel` stdout from
    /// `docli-dotnet project`.
    pub fn input_invalid_with_action(
        message: impl Into<String>,
        cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: message.into(),
            details: serde_json::json!({ "cause": cause.into() }),
            suggested_action: suggested_action.into(),
            docs: None,
        }
    }

    /// Missing `--input` path.
    pub fn input_not_found(path: impl AsRef<std::path::Path>) -> Self {
        let path = path.as_ref().display().to_string();
        Self {
            kind: ErrorKind::NotFound,
            code: ErrorCode::InputNotFound,
            message: format!("input file not found: {path}"),
            details: serde_json::json!({ "path": path }),
            suggested_action: format!("Create or correct the missing input file {path}"),
            docs: None,
        }
    }

    /// `show` asked for artifacts that are not on disk.
    pub fn output_not_found(artifacts: Vec<serde_json::Value>, missing: &[String]) -> Self {
        Self {
            kind: ErrorKind::NotFound,
            code: ErrorCode::OutputNotFound,
            message: "one or more requested artifacts were not found".to_owned(),
            details: serde_json::json!({ "artifacts": artifacts }),
            suggested_action: format!("Generate the missing artifacts: {}", missing.join(", ")),
            docs: None,
        }
    }

    /// Read or write failure. `outputs_written` is set only after a partial write.
    pub fn io(
        cause: impl Into<String>,
        failed_path: impl AsRef<std::path::Path>,
        outputs_written: Option<serde_json::Value>,
    ) -> Self {
        let cause = cause.into();
        let failed_path = failed_path.as_ref().display().to_string();
        let details = match outputs_written {
            Some(outputs_written) => {
                serde_json::json!({ "cause": cause, "outputs_written": outputs_written })
            }
            None => serde_json::json!({ "cause": cause }),
        };
        Self {
            kind: ErrorKind::Dependency,
            code: ErrorCode::Io,
            message: format!("failed to read or write {failed_path}"),
            details,
            suggested_action: format!("Retry after fixing access to {failed_path}: {cause}"),
            docs: None,
        }
    }

    /// Dependency failure with an explicit message. The code stays `DOCLI.IO`.
    ///
    /// `details` is `{ "cause" }` and omits `outputs_written`. Use this for a
    /// `docli-dotnet` or `dotnet` subprocess failure. File read and write
    /// failures stay on [`Self::io`].
    pub fn io_with_action(
        message: impl Into<String>,
        cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self {
            kind: ErrorKind::Dependency,
            code: ErrorCode::Io,
            message: message.into(),
            details: serde_json::json!({ "cause": cause.into() }),
            suggested_action: suggested_action.into(),
            docs: None,
        }
    }

    /// Template pack content failed validation. `cause` becomes `details.cause`.
    ///
    /// `suggested_action` is the recovery sentence (for example, re-run
    /// `docli templates validate` on the pack directory).
    pub fn template_invalid(cause: impl Into<String>, suggested_action: impl Into<String>) -> Self {
        let cause = cause.into();
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::TemplateInvalid,
            message: "template pack is invalid".to_owned(),
            details: serde_json::json!({ "cause": cause }),
            suggested_action: suggested_action.into(),
            docs: Some(REQUIREMENTS_DOCS.to_owned()),
        }
    }

    /// `--theme` JSON is not an object of strings. The code is `DOCLI.INPUT_INVALID`.
    pub fn theme_invalid(cause: impl Into<String>) -> Self {
        let cause = cause.into();
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "theme JSON is not an object of strings".to_owned(),
            details: serde_json::json!({ "cause": cause }),
            suggested_action: format!("Fix the --theme JSON: {cause}"),
            docs: None,
        }
    }

    /// Unknown template id. `details` is `{ "template": "<id>" }`.
    ///
    /// `suggested_action` is the recovery sentence (for example, run
    /// `docli templates list`).
    pub fn template_not_found(
        template: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        let template = template.into();
        Self {
            kind: ErrorKind::NotFound,
            code: ErrorCode::TemplateNotFound,
            message: format!("template not found: {template}"),
            details: serde_json::json!({ "template": template }),
            suggested_action: suggested_action.into(),
            docs: Some(REQUIREMENTS_DOCS.to_owned()),
        }
    }

    /// Unexpected failure.
    pub fn internal(cause: impl Into<String>) -> Self {
        let cause = cause.into();
        Self::internal_with_action(cause.clone(), format!("Report this cause: {cause}"))
    }

    /// Unexpected failure with an operator-facing recovery sentence.
    pub fn internal_with_action(
        cause: impl Into<String>,
        suggested_action: impl Into<String>,
    ) -> Self {
        Self {
            kind: ErrorKind::Internal,
            code: ErrorCode::Internal,
            message: "an unexpected failure occurred".to_owned(),
            details: serde_json::json!({ "cause": cause.into() }),
            suggested_action: suggested_action.into(),
            docs: None,
        }
    }

    /// A schema diff report failed the requested compatibility threshold.
    pub fn diff_gate_failed(report: &crate::diff::report::DiffReport) -> Self {
        Self {
            kind: ErrorKind::Validation,
            code: ErrorCode::DiffGateFailed,
            message: "schema diff failed the requested compatibility gate".to_owned(),
            details: serde_json::json!({"summary": report.summary, "report": report}),
            suggested_action:
                "Review the breaking or unknown schema changes before accepting this version"
                    .to_owned(),
            docs: Some(REQUIREMENTS_DOCS.to_owned()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_code_uses_a_declared_exit_code() {
        for &code in ErrorCode::ALL {
            assert!(
                EXIT_CODES.iter().any(|(exit, _)| *exit == code.exit_code()),
                "{} uses undeclared exit {}",
                code.as_str(),
                code.exit_code()
            );
        }
    }

    #[test]
    fn display_includes_suggested_action_cause_and_docs() {
        let error = ErrorBody {
            kind: ErrorKind::Validation,
            code: ErrorCode::InputInvalid,
            message: "bad model".to_owned(),
            details: serde_json::json!({ "cause": "expected string" }),
            suggested_action: "Fix the model JSON".to_owned(),
            docs: Some("https://example.test/errors".to_owned()),
        };
        let text = error.to_string();
        assert!(text.contains("DOCLI.INPUT_INVALID"));
        assert!(text.contains("bad model"));
        assert!(text.contains("Fix the model JSON"));
        assert!(text.contains("expected string"));
        assert!(text.contains("https://example.test/errors"));
    }

    #[test]
    fn display_omits_missing_cause_and_docs() {
        let error = ErrorBody::usage("Pass --html DIR and/or --markdown FILE");
        let text = error.to_string();
        assert!(text.contains("DOCLI.USAGE"));
        assert!(text.contains("unknown command or invalid flags"));
        assert!(text.contains("Pass --html DIR and/or --markdown FILE"));
        assert!(!text.contains("cause"));
    }

    #[test]
    fn explicit_input_and_io_messages_keep_stable_codes() {
        let input = ErrorBody::input_invalid_with_action(
            "docli-dotnet project returned empty stdout",
            "export host stdout was empty",
            "Make the export host write CliModel JSON to stdout",
        );
        assert_eq!(input.code, ErrorCode::InputInvalid);
        assert_eq!(input.details["cause"], "export host stdout was empty");
        assert!(input.details.get("outputs_written").is_none());
        assert!(!input.message.contains("model JSON is missing"));

        let io = ErrorBody::io_with_action(
            "docli-dotnet project exited 2",
            "build failed",
            "Fix the export project and rerun docli generate --dotnet-project",
        );
        assert_eq!(io.code, ErrorCode::Io);
        assert_eq!(io.kind, ErrorKind::Dependency);
        assert_eq!(io.details.as_object().expect("object").len(), 1);
        assert_eq!(io.details["cause"], "build failed");
        assert!(!io.message.contains("failed to read or write"));
    }
}
