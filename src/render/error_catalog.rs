//! Static HTML for catalog-wide error reference pages.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use pulldown_cmark::{html, CowStr, Event, Options, Parser};
use serde_json::json;

use crate::schema::ErrorCodeSpec;

/// A generated error reference page and its relative output name.
pub struct ErrorPage {
    /// Filename beneath `errors/`.
    pub filename: String,
    /// Complete UTF-8 HTML document.
    pub html: String,
    /// `error-index` or `error-entry`.
    pub kind: &'static str,
}

/// Render an index and one page per error code.
pub fn render_pages(catalog: &[ErrorCodeSpec]) -> Vec<ErrorPage> {
    if catalog.is_empty() {
        return Vec::new();
    }
    let filenames = filenames(catalog);
    let mut pages = vec![ErrorPage {
        filename: "index.html".into(),
        html: render_index(catalog, &filenames),
        kind: "error-index",
    }];
    pages.extend(catalog.iter().map(|entry| ErrorPage {
        filename: filenames[&entry.code].clone(),
        html: render_entry(entry),
        kind: "error-entry",
    }));
    pages
}

fn render_index(catalog: &[ErrorCodeSpec], filenames: &BTreeMap<String, String>) -> String {
    let mut groups = BTreeMap::<String, BTreeMap<String, Vec<&ErrorCodeSpec>>>::new();
    let mut modules = BTreeSet::new();
    for entry in catalog {
        modules.insert(
            entry
                .module
                .clone()
                .unwrap_or_else(|| "Unspecified module".to_owned()),
        );
        groups
            .entry(
                entry
                    .crate_name
                    .as_deref()
                    .unwrap_or("Unspecified crate")
                    .to_owned(),
            )
            .or_default()
            .entry(entry.class.as_deref().unwrap_or("Unclassified").to_owned())
            .or_default()
            .push(entry);
    }
    let mut rows = String::new();
    for (crate_name, classes) in groups {
        rows.push_str(&format!("<h2>{}</h2>", escape(&crate_name)));
        for (class, mut entries) in classes {
            entries.sort_by(|left, right| left.code.cmp(&right.code));
            rows.push_str(&format!(
                "<section aria-label=\"{} {}\"><h3>{}</h3><ul>",
                escape(&crate_name),
                escape(&class),
                escape(&class),
            ));
            for entry in entries {
                let severity = entry.severity.as_deref().unwrap_or("unspecified");
                let search = [
                    entry.code.as_str(),
                    entry.meaning.as_str(),
                    entry.hint.as_deref().unwrap_or_default(),
                    entry.crate_name.as_deref().unwrap_or_default(),
                    entry.class.as_deref().unwrap_or_default(),
                    entry.module.as_deref().unwrap_or("Unspecified module"),
                    severity,
                ]
                .join(" ")
                .to_lowercase();
                rows.push_str(&format!(
                    "<li data-error-row data-module=\"{}\" data-search=\"{}\"><a href=\"{}\"><code>{}</code></a> <span class=\"severity severity-{}\">{}</span><span class=\"meaning\">{}</span></li>",
                    escape(entry.module.as_deref().unwrap_or("Unspecified module")),
                    escape(&search),
                    escape(&filenames[&entry.code]),
                    escape(&entry.code),
                    escape(severity),
                    escape(severity),
                    escape(&entry.meaning),
                ));
            }
            rows.push_str("</ul></section>");
        }
    }
    let data = serde_json::to_value(catalog).expect("ErrorCodeSpec values are serializable");
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Error catalog</title><style>{STYLE}</style></head><body><header><p class=\"eyebrow\">docli error reference</p><h1>Error catalog</h1><label>Search error codes <input id=\"error-search\" type=\"search\" autocomplete=\"off\"></label><label>Filter by module <select id=\"module-filter\"><option value=\"\">All modules</option>{module_options}</select></label></header><main>{rows}</main><script id=\"docli-data\" type=\"application/json\">{data}</script><script>{SEARCH_SCRIPT}</script></body></html>",
        module_options = modules
            .iter()
            .map(|module| format!("<option value=\"{}\">{}</option>", escape(module), escape(module)))
            .collect::<String>(),
        data = crate::templates::embed_json(&json!({"error_catalog": data})),
    )
}

fn render_entry(entry: &ErrorCodeSpec) -> String {
    let severity = entry.severity.as_deref().unwrap_or("unspecified");
    let placeholders = entry
        .placeholders
        .iter()
        .map(|placeholder| placeholder.name.as_str())
        .collect::<Vec<_>>();
    let mut metadata = String::new();
    metadata_row(&mut metadata, "Crate", entry.crate_name.as_deref());
    metadata_row(&mut metadata, "Module", entry.module.as_deref());
    metadata_row(&mut metadata, "Class", entry.class.as_deref());
    metadata_row(&mut metadata, "Severity", Some(severity));
    metadata_row(&mut metadata, "Since", entry.since.as_deref());
    metadata_row(&mut metadata, "Deprecated", entry.deprecated.as_deref());
    let exit_status = if entry.exit_code_varies_by_command == Some(true) {
        Some("varies by command".to_owned())
    } else {
        entry.exit_code.map(|code| code.to_string())
    };
    metadata_row(&mut metadata, "Exit status", exit_status.as_deref());
    metadata_row(
        &mut metadata,
        "Python exception",
        entry.python_exception.as_deref(),
    );

    let placeholder_html = entry
        .placeholders
        .iter()
        .map(|placeholder| {
            let mut row = format!("<dt><code>{}</code></dt><dd>", escape(&placeholder.name));
            if let Some(kind) = &placeholder.kind {
                row.push_str(&format!("<span class=\"muted\">{}.</span> ", escape(kind)));
            }
            if let Some(description) = &placeholder.description {
                row.push_str(&escape(description));
            }
            row.push_str("</dd>");
            row
        })
        .collect::<String>();
    let hint = entry
        .hint
        .as_deref()
        .map(|hint| {
            format!(
                "<aside><h2>Hint</h2><p>{}</p></aside>",
                render_message(hint, &placeholders)
            )
        })
        .unwrap_or_default();
    let description = entry
        .description
        .as_deref()
        .map(render_markdown)
        .unwrap_or_default();
    let alternatives = entry
        .alternative_messages
        .iter()
        .map(|message| {
            format!(
                "<li><code>{}</code></li>",
                render_message(message, &placeholders)
            )
        })
        .collect::<String>();
    let alternatives = if alternatives.is_empty() {
        String::new()
    } else {
        format!("<section><h2>Alternative messages</h2><ul>{alternatives}</ul></section>")
    };
    let class_description = entry
        .class_description
        .as_deref()
        .map(|description| format!("<p class=\"class-description\">{}</p>", escape(description)))
        .unwrap_or_default();
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{code} · Error catalog</title><style>{STYLE}</style></head><body><header><a href=\"index.html\">Error catalog</a><p class=\"eyebrow\">{crate_name} · {class}</p><h1><code>{code}</code></h1><span class=\"severity severity-{severity}\">{severity}</span>{class_description}<p class=\"message\">{message}</p></header><main><section><h2>Details</h2><dl>{metadata}</dl></section>{placeholder_section}{hint}<section><h2>Description</h2>{description}</section>{alternatives}</main></body></html>",
        code = escape(&entry.code),
        crate_name = escape(entry.crate_name.as_deref().unwrap_or("Unspecified crate")),
        class = escape(entry.class.as_deref().unwrap_or("Unclassified")),
        severity = escape(severity),
        message = render_message(&entry.meaning, &placeholders),
        placeholder_section = if placeholder_html.is_empty() {
            String::new()
        } else {
            format!("<section><h2>Message placeholders</h2><dl>{placeholder_html}</dl></section>")
        },
    )
}

fn filenames(catalog: &[ErrorCodeSpec]) -> BTreeMap<String, String> {
    let mut filenames = BTreeMap::new();
    let mut used = HashSet::new();
    for entry in catalog {
        let slug = slug(&entry.code);
        let mut filename = format!("{slug}.html");
        let mut suffix = 2usize;
        while !used.insert(filename.clone()) {
            filename = format!("{slug}-{suffix}.html");
            suffix += 1;
        }
        filenames.insert(entry.code.clone(), filename);
    }
    filenames
}

fn slug(value: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            if dash && !out.is_empty() {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
            dash = false;
        } else {
            dash = true;
        }
    }
    if out.is_empty() {
        "error".into()
    } else {
        out
    }
}

fn metadata_row(out: &mut String, label: &str, value: Option<&str>) {
    if let Some(value) = value {
        out.push_str(&format!(
            "<dt>{}</dt><dd>{}</dd>",
            escape(label),
            escape(value)
        ));
    }
}

fn render_message(message: &str, placeholders: &[&str]) -> String {
    let mut output = String::new();
    let mut cursor = 0;
    while cursor < message.len() {
        let next = placeholders
            .iter()
            .filter_map(|name| {
                let token = format!("{{{name}}}");
                message[cursor..]
                    .find(&token)
                    .map(|offset| (cursor + offset, token))
            })
            .min_by_key(|(offset, _)| *offset);
        let Some((position, token)) = next else {
            output.push_str(&escape(&message[cursor..]));
            break;
        };
        output.push_str(&escape(&message[cursor..position]));
        output.push_str(&format!(
            "<code class=\"error-placeholder\">{}</code>",
            escape(&token)
        ));
        cursor = position + token.len();
    }
    output
}

fn render_markdown(markdown: &str) -> String {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let parser = Parser::new_ext(markdown, options).map(|event| match event {
        Event::Html(raw) | Event::InlineHtml(raw) => Event::Text(CowStr::from(raw.into_string())),
        other => other,
    });
    let mut html = String::new();
    html::push_html(&mut html, parser);
    html
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

const STYLE: &str = r#"
:root{color-scheme:light dark;font:16px/1.55 system-ui,sans-serif;--surface:#fff;--ink:#18212a;--muted:#536273;--line:#d7e0e8;--accent:#176b87}
@media(prefers-color-scheme:dark){:root{--surface:#131a20;--ink:#e8eef3;--muted:#b0bdc8;--line:#35424d;--accent:#78cbe5}}
*{box-sizing:border-box}body{margin:0;background:var(--surface);color:var(--ink)}header,main{max-width:58rem;margin:0 auto;padding:1.5rem}header{border-bottom:1px solid var(--line)}h1{margin:.2rem 0;font-size:2rem}h1 code,.message code,li code{overflow-wrap:anywhere}h2{margin:1.5rem 0 .4rem;font-size:1.25rem}h3{margin:.7rem 0}.eyebrow,.muted{color:var(--muted)}input{margin-left:.5rem;padding:.45rem;border:1px solid var(--line);border-radius:.3rem}ul{padding-left:1.3rem}li{padding:.35rem 0}a{color:var(--accent)}.severity{display:inline-block;border:1px solid currentColor;border-radius:1rem;padding:.05rem .55rem;font-size:.78rem;font-weight:650}.severity-error{color:#b42318}.severity-warning{color:#9a6700}.severity-info{color:#176b87}.meaning{margin-left:.5rem}dl{display:grid;grid-template-columns:max-content 1fr;gap:.25rem .8rem}dt{font-weight:650}dd{margin:0}.message{font-size:1.15rem}.error-placeholder{border-radius:.2rem;background:color-mix(in srgb,var(--accent),transparent 88%);padding:.08rem .25rem}section,aside{border-bottom:1px solid var(--line);padding-bottom:1rem}
"#;

const SEARCH_SCRIPT: &str = r#"const search=document.getElementById('error-search');const moduleFilter=document.getElementById('module-filter');function filterRows(){const query=search.value.trim().toLowerCase();const module=moduleFilter.value;for(const row of document.querySelectorAll('[data-error-row]'))row.hidden=!row.dataset.search.includes(query)||(module!==''&&row.dataset.module!==module);}search.addEventListener('input',filterRows);moduleFilter.addEventListener('change',filterRows);"#;

#[cfg(test)]
mod tests {
    use super::{render_message, render_pages};
    use crate::schema::ErrorCodeSpec;
    use serde_json::json;

    #[test]
    fn error_pages_escape_messages_and_render_placeholders_and_markdown() {
        let entry: ErrorCodeSpec = serde_json::from_value(json!({
            "code":"DEMO.INVALID",
            "meaning":"invalid <input> {name}",
            "description":"A **bold** description.\n\n<script>alert(1)</script>",
            "class":"INPUT",
            "crate":"demo",
            "severity":"error",
            "placeholders":[{"name":"name"}],
            "hint":"inspect {name}"
        }))
        .unwrap();
        let pages = render_pages(&[entry]);
        assert_eq!(pages.len(), 2);
        let detail = &pages[1].html;
        assert!(detail.contains("<code class=\"error-placeholder\">{name}</code>"));
        assert!(detail.contains("<strong>bold</strong>"));
        assert!(detail.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(detail.contains("&lt;input&gt;"));
        assert_eq!(
            render_message("x {name}", &["name"]),
            "x <code class=\"error-placeholder\">{name}</code>"
        );
    }

    #[test]
    fn long_error_codes_wrap_in_headings_messages_and_lists() {
        let entry: ErrorCodeSpec = serde_json::from_value(json!({
            "code":"ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH_WITH_EXTRA_LONG_SUFFIX",
            "meaning":"invalid {path}",
            "severity":"error"
        }))
        .unwrap();
        let pages = render_pages(&[entry]);
        assert!(pages.iter().all(|page| page
            .html
            .contains("h1 code,.message code,li code{overflow-wrap:anywhere}")));
    }

    #[test]
    fn index_groups_by_crate_class_code_and_offers_module_filter() {
        let catalog: Vec<ErrorCodeSpec> = serde_json::from_value(json!([
            {"code":"Z.LATE","meaning":"z","crate":"z-crate","class":"INPUT","module":"module-z","severity":"error"},
            {"code":"B.SECOND","meaning":"b","crate":"a-crate","class":"INPUT","module":"module-b","severity":"warning"},
            {"code":"A.FIRST","meaning":"a","crate":"a-crate","class":"INPUT","module":"module-a","severity":"error"},
            {"code":"C.OTHER","meaning":"c","crate":"a-crate","class":"OUTPUT","module":"module-c","severity":"info"}
        ]))
        .unwrap();
        let pages = render_pages(&catalog);
        let index = &pages[0].html;
        let a_crate = index.find("<h2>a-crate</h2>").unwrap();
        let z_crate = index.find("<h2>z-crate</h2>").unwrap();
        assert!(a_crate < z_crate);
        let first = index.find("<h3>INPUT</h3>").unwrap();
        let second = index.find("<h3>OUTPUT</h3>").unwrap();
        assert!(first < second);
        let first_code = index.find("A.FIRST</code>").unwrap();
        let second_code = index.find("B.SECOND</code>").unwrap();
        assert!(first_code < second_code);
        assert_eq!(index.matches("<h2>a-crate</h2>").count(), 1);
        assert!(index.contains("id=\"module-filter\""));
        assert!(index.contains("data-module=\"module-a\""));
        assert!(!index.contains("<h2>module-a</h2>") && !index.contains("<h3>module-a</h3>"));
    }
}
