//! `docli` — a language-agnostic CLI documentation generator.
//!
//! Consumes a neutral command-tree JSON ([`CliModel`]). The `render` feature
//! (enabled by default) adds HTML and Markdown rendering and CLI operations.
//! The model adapter and search index are available without default features.

pub mod clap_model;
#[cfg(feature = "render")]
#[doc(hidden)]
pub mod cli;
#[cfg(feature = "render")]
pub mod contract;
pub mod diff;
#[cfg(feature = "render")]
pub mod error_catalog;
pub mod input_error;
#[cfg(feature = "render")]
pub mod ops;
#[cfg(feature = "render")]
pub mod render;
pub mod schema;
pub mod schema_snapshot;
pub mod search;
#[cfg(feature = "render")]
pub mod templates;

#[doc(inline)]
pub use clap_model::from_clap;
#[doc(inline)]
pub use schema::{
    validate_reserved_shapes, ArgumentSpec, CliModel, EnvVar, ErrorCodePlaceholder, ErrorCodeSpec,
    ExitCode, ModelIssue, ModelIssueKind, OptionSpec, Sections, SeeAlso,
};
#[doc(inline)]
pub use search::{matching_anchors, search_index, SearchEntry};

#[cfg(all(test, feature = "render"))]
mod js_tests;
