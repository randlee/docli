//! Search index embedded in the generated HTML page.
//!
//! [`search_index`] walks a [`CliModel`] into [`SearchEntry`] values.
//! [`matching_anchors`] reports which command anchors a query reveals,
//! including ancestors, without a browser. The HTML renderer embeds the
//! index as `#docli-search` and does not rebuild it from `#docli-data`.

#[cfg(feature = "render")]
use std::collections::BTreeMap;
use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::schema::CliModel;

/// Windows device names reserved in generated paths and schema names.
pub(crate) const RESERVED_NAMES: &[&str] = &[
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8",
    "com9", "lpt1", "lpt2", "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// Additional names reserved by schema reference directories.
pub(crate) const SCHEMA_INDEX_NAME: &str = "index";
pub(crate) const SCHEMA_RESERVED_NAMES: &[&str] = &[SCHEMA_INDEX_NAME, "changes"];

#[cfg(feature = "render")]
pub(crate) fn schema_reserved_names() -> Vec<&'static str> {
    RESERVED_NAMES
        .iter()
        .copied()
        .chain(SCHEMA_RESERVED_NAMES.iter().copied())
        .collect()
}
#[cfg(feature = "render")]
pub(crate) fn error_reserved_names() -> Vec<&'static str> {
    RESERVED_NAMES
        .iter()
        .copied()
        .chain(std::iter::once(SCHEMA_INDEX_NAME))
        .collect()
}

/// Searchable terms for one command and its ancestor anchors.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct SearchEntry {
    /// Slash-free slug of this command's path.
    pub anchor: String,
    /// Ancestor anchors from the root down to the parent.
    pub ancestors: Vec<String>,
    /// Command, option, and argument strings used for matching.
    pub terms: Vec<String>,
}

/// Builds one [`SearchEntry`] per command in preorder.
///
/// Terms are the command name, each option's `name`, `long`, and `short`,
/// and each argument `name`. Empty strings are omitted so a blank term
/// cannot match every query.
///
/// Each anchor is the command-path slug. When a later command produces a
/// slug already stored, it receives the next free `-2`, `-3`, ... suffix.
/// The first command in preorder keeps the unsuffixed slug.
///
/// # Examples
///
/// ```
/// let model: docli::CliModel = serde_json::from_str(
///     r#"{"name":"demo","subcommands":[{"name":"run"}]}"#,
/// )?;
/// let index = docli::search_index(&model);
/// assert_eq!(index[1].anchor, "demo-run");
/// assert_eq!(index[1].ancestors, vec!["demo".to_string()]);
/// Ok::<(), serde_json::Error>(())
/// ```
pub fn search_index(model: &CliModel) -> Vec<SearchEntry> {
    search_index_with_reserved(model, false)
}

pub(crate) fn search_index_with_reserved(model: &CliModel, reserve: bool) -> Vec<SearchEntry> {
    let mut index = Vec::new();
    let mut names = Vec::new();
    let mut ancestors = Vec::new();
    let mut used = if reserve {
        reserved_anchors()
    } else {
        BTreeSet::new()
    };
    walk(model, &mut names, &mut ancestors, &mut index, &mut used);
    index
}

#[cfg(feature = "render")]
pub(crate) fn command_anchors_by_path(
    model: &CliModel,
    reserve: bool,
) -> BTreeMap<Vec<String>, String> {
    fn visit(
        command: &CliModel,
        path: &mut Vec<String>,
        used: &mut BTreeSet<String>,
        anchors: &mut BTreeMap<Vec<String>, String>,
    ) {
        path.push(command.name.clone());
        let anchor = unique_anchor(&anchor_for_path(path), used);
        anchors.insert(path.clone(), anchor);
        for child in &command.subcommands {
            visit(child, path, used, anchors);
        }
        path.pop();
    }

    let mut used = if reserve {
        reserved_anchors()
    } else {
        BTreeSet::new()
    };
    let mut anchors = BTreeMap::new();
    visit(model, &mut Vec::new(), &mut used, &mut anchors);
    anchors
}

/// Returns matching command anchors plus every ancestor anchor.
///
/// An empty `query` matches nothing. After both sides are lowercased, a term
/// matches when either string contains the other.
///
/// # Examples
///
/// ```
/// let model: docli::CliModel = serde_json::from_str(
///     r#"{"name":"demo","subcommands":[{"name":"run","options":[{"name":"verbose","long":"--verbose"}]}]}"#,
/// )?;
/// let index = docli::search_index(&model);
/// let hits = docli::matching_anchors(&index, "run");
/// assert!(hits.contains("demo"));
/// assert!(hits.contains("demo-run"));
/// assert!(docli::matching_anchors(&index, "").is_empty());
/// Ok::<(), serde_json::Error>(())
/// ```
pub fn matching_anchors(index: &[SearchEntry], query: &str) -> BTreeSet<String> {
    let mut hits = BTreeSet::new();
    if query.is_empty() {
        return hits;
    }
    let query = query.to_lowercase();
    for entry in index {
        let matched = entry.terms.iter().any(|term| {
            let term = term.to_lowercase();
            !term.is_empty() && (term.contains(&query) || query.contains(&term))
        });
        if matched {
            hits.insert(entry.anchor.clone());
            hits.extend(entry.ancestors.iter().cloned());
        }
    }
    hits
}

#[cfg(feature = "render")]
pub(crate) fn reference_name(value: &str, prefix: &str, used: &mut BTreeSet<String>) -> String {
    use sha2::{Digest, Sha256};
    let mut name = slug(value);
    if name.is_empty() {
        name = format!("{prefix}-{:x}", Sha256::digest(value.as_bytes()))[..prefix.len() + 9]
            .to_owned();
    }
    unique_anchor(&name, used)
}

/// DOM ids owned by bundled pack templates and their app scripts.
pub(crate) const RESERVED_ANCHORS: &[&str] = &[
    "cli-doc-option-card",
    "detail",
    "docli-cli-doc-pack",
    "docli-data",
    "docli-default-pack",
    "docli-fancytree-nav-pack",
    "docli-quarto-docs-pack",
    "docli-search",
    "docli-search-status",
    "docli-status",
    "quarto-content",
    "quarto-document-content",
    "quarto-header",
    "quarto-sidebar",
    "search",
    "sidebar-toggle",
    "tree",
];

pub(crate) fn reserved_anchors() -> BTreeSet<String> {
    RESERVED_ANCHORS.iter().map(|id| (*id).to_owned()).collect()
}

/// Slash-free slug for the command path `names`.
///
/// Joins `names` with one space, lowercases, collapses every
/// non-alphanumeric run to a single `-`, and trims `-` from both ends.
pub(crate) fn anchor_for_path(names: &[String]) -> String {
    slug(&names.join(" "))
}

/// Returns `base`, or the next free `base-2`, `base-3`, ... form.
///
/// `used` records anchors already emitted in this walk. The caller walks in
/// preorder, so the first command keeps `base`.
pub(crate) fn unique_anchor(base: &str, used: &mut BTreeSet<String>) -> String {
    if used.insert(base.to_string()) {
        return base.to_string();
    }
    let mut suffix = 2usize;
    loop {
        let candidate = format!("{base}-{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix += 1;
    }
}

pub(crate) fn slug(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_dash {
                out.push('-');
                pending_dash = false;
            }
            out.push(ch.to_ascii_lowercase());
        } else if !out.is_empty() {
            pending_dash = true;
        }
    }
    out
}

fn walk(
    command: &CliModel,
    names: &mut Vec<String>,
    ancestors: &mut Vec<String>,
    index: &mut Vec<SearchEntry>,
    used: &mut BTreeSet<String>,
) {
    names.push(command.name.clone());
    let anchor = unique_anchor(&anchor_for_path(names), used);
    index.push(SearchEntry {
        anchor: anchor.clone(),
        ancestors: ancestors.clone(),
        terms: terms_for(command),
    });
    ancestors.push(anchor);
    for sub in &command.subcommands {
        walk(sub, names, ancestors, index, used);
    }
    ancestors.pop();
    names.pop();
}

fn terms_for(command: &CliModel) -> Vec<String> {
    let mut terms = Vec::new();
    push_term(&mut terms, &command.name);
    for option in &command.options {
        push_term(&mut terms, &option.name);
        if let Some(long) = &option.long {
            push_term(&mut terms, long);
        }
        if let Some(short) = &option.short {
            push_term(&mut terms, short);
        }
    }
    for argument in &command.arguments {
        push_term(&mut terms, &argument.name);
    }
    for environment in &command.sections.environment {
        push_term(&mut terms, &environment.name);
        push_term(&mut terms, &environment.description);
        if let Some(option) = &environment.option {
            push_term(&mut terms, option);
        }
    }
    for code in &command.sections.exit_codes {
        push_term(&mut terms, &code.code.to_string());
        push_term(&mut terms, &code.meaning);
    }
    for code in &command.sections.error_codes {
        push_term(&mut terms, &code.code);
        push_term(&mut terms, &code.meaning);
        if let Some(exit_code) = code.exit_code {
            push_term(&mut terms, &exit_code.to_string());
        }
    }
    terms
}

fn push_term(terms: &mut Vec<String>, value: &str) {
    if !value.is_empty() {
        terms.push(value.to_string());
    }
}

#[cfg(test)]
mod search_index {
    #[cfg(feature = "render")]
    use super::reference_name;
    use super::{matching_anchors, search_index};
    use crate::schema::CliModel;

    fn model(json: &str) -> CliModel {
        serde_json::from_str(json).expect("parse model")
    }

    fn nested_verbose() -> CliModel {
        model(
            r#"{
                "name": "demo",
                "subcommands": [{
                    "name": "run",
                    "options": [{
                        "name": "verbose",
                        "long": "--verbose",
                        "short": "-v"
                    }]
                }]
            }"#,
        )
    }

    #[test]
    fn run_query_includes_demo_and_demo_run() {
        let index = search_index(&nested_verbose());
        let hits = matching_anchors(&index, "run");
        assert!(hits.contains("demo"));
        assert!(hits.contains("demo-run"));
    }

    #[test]
    fn verbose_query_includes_owner_and_ancestors() {
        let index = search_index(&nested_verbose());
        let run = index
            .iter()
            .find(|entry| entry.anchor == "demo-run")
            .expect("run entry");
        assert_eq!(run.ancestors, vec!["demo".to_string()]);
        assert!(run.terms.iter().any(|term| term == "--verbose"));
        assert!(run.terms.iter().any(|term| term == "-v"));
        assert!(run.terms.iter().any(|term| term == "verbose"));

        let hits = matching_anchors(&index, "--verbose");
        assert!(hits.contains("demo-run"));
        assert!(hits.contains("demo"));
    }

    #[test]
    fn empty_query_matches_nothing() {
        let index = search_index(&nested_verbose());
        assert!(matching_anchors(&index, "").is_empty());
    }

    #[test]
    fn unmatched_query_is_empty() {
        let index = search_index(&nested_verbose());
        assert!(matching_anchors(&index, "zzzz-no-such-term").is_empty());
    }

    #[test]
    fn parent_option_match_omits_unrelated_child() {
        let index = search_index(&model(
            r#"{
                "name": "demo",
                "options": [{"name": "file", "long": "--path"}],
                "subcommands": [{"name": "run"}]
            }"#,
        ));
        let hits = matching_anchors(&index, "--path");
        assert!(hits.contains("demo"));
        assert!(!hits.contains("demo-run"));
    }

    #[test]
    fn reserved_section_names_and_codes_are_searchable() {
        let model = model(
            r#"{
                "name":"demo",
                "sections":{
                    "environment":[{"name":"CUSTOM_CONFIG","description":"config path","option":"--config"}],
                    "exit_codes":[{"code":7,"meaning":"partial result"}],
                    "error_codes":[{"code":"CUSTOM.INVALID","meaning":"invalid input","exit_code":2}]
                }
            }"#,
        );
        let index = search_index(&model);
        for query in [
            "CUSTOM_CONFIG",
            "CUSTOM.INVALID",
            "partial result",
            "config path",
        ] {
            assert!(
                matching_anchors(&index, query).contains("demo"),
                "query {query:?} did not match docli"
            );
        }
    }

    #[test]
    fn colliding_slugs_receive_numeric_suffixes() {
        let index = search_index(&model(
            r#"{"name":"demo","subcommands":[
                {"name":"Run Once"},
                {"name":"run-once"},
                {"name":"run once"}
            ]}"#,
        ));
        assert_eq!(index[1].anchor, "demo-run-once");
        assert_eq!(index[1].ancestors, vec!["demo".to_string()]);
        assert_eq!(index[2].anchor, "demo-run-once-2");
        assert_eq!(index[2].ancestors, vec!["demo".to_string()]);
        assert_eq!(index[3].anchor, "demo-run-once-3");
        assert_eq!(index[3].ancestors, vec!["demo".to_string()]);
    }

    #[test]
    fn suffix_skips_a_slug_that_already_uses_that_suffix() {
        let index = search_index(&model(
            r#"{"name":"demo","subcommands":[
                {"name":"Run Once"},
                {"name":"run-once-2"},
                {"name":"run-once"}
            ]}"#,
        ));
        assert_eq!(index[1].anchor, "demo-run-once");
        assert_eq!(index[2].anchor, "demo-run-once-2");
        assert_eq!(index[3].anchor, "demo-run-once-3");
        let anchors: Vec<&str> = index.iter().map(|entry| entry.anchor.as_str()).collect();
        let mut unique = anchors.clone();
        unique.sort_unstable();
        unique.dedup();
        assert_eq!(anchors.len(), unique.len());
    }

    #[cfg(feature = "render")]
    #[test]
    fn reference_name_hash_fallback_is_stable_distinct_and_bounded() {
        use sha2::{Digest, Sha256};
        use std::collections::{BTreeMap, BTreeSet};

        let values = ["日本語", "!!!", "猫"];
        let mut used = BTreeSet::new();
        let names: BTreeMap<_, _> = values
            .iter()
            .map(|value| (*value, reference_name(value, "error", &mut used)))
            .collect();
        assert_eq!(names.values().collect::<BTreeSet<_>>().len(), values.len());
        for (value, name) in &names {
            let digest = format!("{:x}", Sha256::digest(value.as_bytes()));
            assert_eq!(name, &format!("error-{}", &digest[..8]));
            assert_eq!(name.len(), "error-12345678".len());
        }

        let mut reverse_used = BTreeSet::new();
        let reverse_names: BTreeMap<_, _> = values
            .iter()
            .rev()
            .map(|value| (*value, reference_name(value, "error", &mut reverse_used)))
            .collect();
        assert_eq!(names, reverse_names);
    }

    #[test]
    fn anchor_lowercases_and_collapses_symbols() {
        let index = search_index(&model(
            r#"{"name":"Demo","subcommands":[{"name":"Run Once"},{"name":"a--b"}]}"#,
        ));
        assert_eq!(index[0].anchor, "demo");
        assert!(index[0].ancestors.is_empty());
        assert_eq!(index[1].anchor, "demo-run-once");
        assert_eq!(index[1].ancestors, vec!["demo".to_string()]);
        assert_eq!(index[2].anchor, "demo-a-b");
    }

    #[test]
    fn non_ascii_letters_do_not_map_into_ascii_slug_chars() {
        // U+212A KELVIN SIGN lowercases to ASCII "k" in Unicode, but slug keeps only ASCII alnum.
        let index = search_index(&model(r#"{"name":"Kelvin"}"#));
        assert_eq!(index[0].anchor, "elvin");
    }

    #[test]
    fn argument_name_matches_its_owner() {
        let index = search_index(&model(
            r#"{"name":"demo","arguments":[{"name":"config"}],"subcommands":[{"name":"run"}]}"#,
        ));
        let hits = matching_anchors(&index, "config");
        assert!(hits.contains("demo"));
        assert!(!hits.contains("demo-run"));
    }
}
