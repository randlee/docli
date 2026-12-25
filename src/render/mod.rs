//! Renderers: turn a [`CliModel`] into HTML and Markdown.
//!
//! HTML bytes come from the embedded `default` template pack. This module
//! does not write files or build envelopes.
pub mod error_catalog;
pub mod html;
pub mod markdown;

pub(crate) mod reference_style;

pub(crate) mod schema;
