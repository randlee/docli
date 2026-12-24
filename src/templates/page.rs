//! Static command tree and HTML/JSON escaping for pack render.
//!
//! The tree markup must stay byte-identical to the Phase A renderer: caret
//! and command buttons are siblings, and anchors follow [`unique_anchor`].

use std::collections::BTreeSet;
use std::fmt::Write;

use minijinja::Value;

use crate::schema::CliModel;
use crate::search::{anchor_for_path, reserved_anchors, unique_anchor};

pub(crate) fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

/// Phase A HTML escape as a MiniJinja filter.
///
/// MiniJinja's HTML escape also rewrites `'` and `/`. This filter keeps the
/// Phase A replacements so command names stay byte-compatible.
pub(crate) fn docli_escape(value: String) -> Value {
    Value::from_safe_string(escape_html(&value))
}

/// Serializes JSON safely for embedding in an HTML script element.
pub(crate) fn embed_json(value: &impl serde::Serialize) -> Result<String, serde_json::Error> {
    let json = serde_json::to_string(value)?;
    Ok(json
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029"))
}

pub(crate) fn render_tree(model: &CliModel) -> String {
    render_tree_with_ids(model, false)
}

pub(crate) fn render_tree_with_ids(model: &CliModel, ids: bool) -> String {
    let mut names = Vec::new();
    let mut used = if ids {
        reserved_anchors()
    } else {
        BTreeSet::new()
    };
    let mut out = String::from("<ul>");
    render_node(model, &mut names, &mut used, &mut out, ids);
    out.push_str("</ul>");
    out
}

/// Appends the HTML for `command` and its subcommands.
///
/// Writing into `out` cannot fail for a valid [`CliModel`]: `out` is a
/// [`String`], and [`std::fmt::Write`] for [`String`] does not return an error.
fn render_node(
    command: &CliModel,
    names: &mut Vec<String>,
    used: &mut BTreeSet<String>,
    out: &mut String,
    ids: bool,
) {
    names.push(command.name.clone());
    let anchor = unique_anchor(&anchor_for_path(names), used);
    let has_children = !command.subcommands.is_empty();
    let class = if has_children {
        "node open"
    } else {
        "node leaf"
    };
    let expanded = if has_children { "true" } else { "false" };
    let name = escape_html(&command.name);
    let id = if ids {
        format!(" id=\"{anchor}\"")
    } else {
        String::new()
    };
    write!(
        out,
        "<li class=\"{class}\"{id} data-anchor=\"{anchor}\"><button type=\"button\" class=\"docli-caret\" aria-expanded=\"{expanded}\"></button><button type=\"button\" class=\"docli-cmd\" data-anchor=\"{anchor}\">{name}</button>"
    )
    .expect("write html");
    if has_children {
        out.push_str("<ul class=\"children\">");
        for sub in &command.subcommands {
            render_node(sub, names, used, out, ids);
        }
        out.push_str("</ul>");
    }
    out.push_str("</li>");
    names.pop();
}

#[cfg(test)]
mod json_embedding_tests {
    use super::embed_json;
    use serde::ser::{Error, Serializer};

    #[test]
    fn scripts_escape_html_and_javascript_line_separators_losslessly() {
        let input = "<>&\u{2028}\u{2029}</script><!--";
        let encoded = embed_json(&input).unwrap();
        assert_eq!(
            encoded,
            r#""\u003c\u003e\u0026\u2028\u2029\u003c/script\u003e\u003c!--""#
        );
        assert_eq!(serde_json::from_str::<String>(&encoded).unwrap(), input);
    }

    #[test]
    fn serialization_errors_are_returned() {
        struct Fails;
        impl serde::Serialize for Fails {
            fn serialize<S: Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(S::Error::custom("controlled failure"))
            }
        }
        assert!(embed_json(&Fails)
            .unwrap_err()
            .to_string()
            .contains("controlled failure"));
    }
}
