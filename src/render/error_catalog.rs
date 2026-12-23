//! Static HTML for catalog-wide error reference pages.

use std::collections::{BTreeMap, BTreeSet};

use crate::render::reference_style::{BASE, ERROR};
use crate::search::{reference_name, RESERVED_NAMES};
use crate::templates::page::escape_html as escape;
use pulldown_cmark::{html, CowStr, Event, Options, Parser, Tag};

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
pub fn render_pages(catalog: &[ErrorCodeSpec]) -> Result<Vec<ErrorPage>, serde_json::Error> {
    if catalog.is_empty() {
        return Ok(Vec::new());
    }
    let mut used: BTreeSet<String> = RESERVED_NAMES
        .iter()
        .copied()
        .chain(["index"])
        .map(str::to_owned)
        .collect();
    let filenames: BTreeMap<String, String> = catalog
        .iter()
        .map(|entry| {
            (
                entry.code.clone(),
                format!("{}.html", reference_name(&entry.code, "error", &mut used)),
            )
        })
        .collect();
    let mut pages = vec![ErrorPage {
        filename: "index.html".into(),
        html: render_index(catalog, &filenames)?,
        kind: "error-index",
    }];
    pages.extend(catalog.iter().map(|entry| ErrorPage {
        filename: filenames[&entry.code].clone(),
        html: render_entry(entry),
        kind: "error-entry",
    }));
    Ok(pages)
}

fn render_index(
    catalog: &[ErrorCodeSpec],
    filenames: &BTreeMap<String, String>,
) -> Result<String, serde_json::Error> {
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
    let mut groups_html = String::new();
    for (crate_name, classes) in groups {
        groups_html.push_str(&format!(
            "<section class=\"error-crate\" data-error-crate><h2>{}</h2>",
            escape(&crate_name)
        ));
        for (class, mut entries) in classes {
            entries.sort_by(|left, right| left.code.cmp(&right.code));
            groups_html.push_str(&format!(
                "<section class=\"error-class\" data-error-class aria-label=\"{} {}\"><h3>{}</h3><table class=\"error-index-table\"><thead><tr><th scope=\"col\">Severity</th><th scope=\"col\">Code</th><th scope=\"col\">Description</th></tr></thead><tbody>",
                escape(&crate_name),
                escape(&class),
                escape(&class),
            ));
            for entry in entries {
                let severity = entry.severity.as_deref().unwrap_or("unspecified");
                let description = entry
                    .description
                    .as_deref()
                    .filter(|description| !description.trim().is_empty())
                    .map(render_inline_markdown)
                    .unwrap_or_else(|| {
                        let placeholders = entry
                            .placeholders
                            .iter()
                            .map(|placeholder| placeholder.name.as_str())
                            .collect::<Vec<_>>();
                        render_message(&entry.meaning, &placeholders)
                    });
                let search = [
                    entry.code.as_str(),
                    entry.meaning.as_str(),
                    entry.description.as_deref().unwrap_or_default(),
                    entry.hint.as_deref().unwrap_or_default(),
                    entry.crate_name.as_deref().unwrap_or_default(),
                    entry.class.as_deref().unwrap_or_default(),
                    entry.module.as_deref().unwrap_or("Unspecified module"),
                    severity,
                ]
                .join(" ")
                .to_lowercase();
                groups_html.push_str(&format!(
                    "<tr data-error-row data-module=\"{}\" data-search=\"{}\"><td><span class=\"severity severity-{}\">{}</span></td><td><a href=\"{}\"><code>{}</code></a></td><td class=\"error-description\">{description}</td></tr>",
                    escape(entry.module.as_deref().unwrap_or("Unspecified module")),
                    escape(&search),
                    escape(severity),
                    escape(severity),
                    escape(&filenames[&entry.code]),
                    escape(&entry.code),
                ));
            }
            groups_html.push_str("</tbody></table></section>");
        }
        groups_html.push_str("</section>");
    }
    #[derive(serde::Serialize)]
    struct CatalogData<'a> {
        error_catalog: &'a [ErrorCodeSpec],
    }
    let style = format!("{BASE}{ERROR}");
    let data = crate::templates::embed_json(&CatalogData {
        error_catalog: catalog,
    })?;
    Ok(format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Error catalog</title><style>{style}</style></head><body><header><p class=\"eyebrow\">docli error reference</p><h1>Error catalog</h1><label>Search error codes <input id=\"error-search\" type=\"search\" autocomplete=\"off\"></label><label>Filter by module <select id=\"module-filter\"><option value=\"\">All modules</option>{module_options}</select></label></header><main><p id=\"no-error-matches\" hidden>No matching errors</p>{groups_html}</main><script id=\"docli-data\" type=\"application/json\">{data}</script><script>{SEARCH_SCRIPT}</script></body></html>",
        groups_html = groups_html,
        module_options = modules
            .iter()
            .map(|module| format!("<option value=\"{}\">{}</option>", escape(module), escape(module)))
            .collect::<String>(),
        data = data,
    ))
}

fn render_entry(entry: &ErrorCodeSpec) -> String {
    let style = format!("{BASE}{ERROR}");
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
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{code} · Error catalog</title><style>{style}</style></head><body><header><a href=\"index.html\">Error catalog</a><p class=\"eyebrow\">{crate_name} · {class}</p><h1><code>{code}</code></h1><span class=\"severity severity-{severity}\">{severity}</span>{class_description}<p class=\"message\">{message}</p></header><main><section><h2>Details</h2><dl>{metadata}</dl></section>{placeholder_section}{hint}<section><h2>Description</h2>{description}</section>{alternatives}</main></body></html>",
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
        Event::Start(Tag::Link {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Link {
            link_type,
            dest_url: safe_markdown_url(dest_url),
            title,
            id,
        }),
        Event::Start(Tag::Image {
            link_type,
            dest_url,
            title,
            id,
        }) => Event::Start(Tag::Image {
            link_type,
            dest_url: safe_markdown_url(dest_url),
            title,
            id,
        }),
        other => other,
    });
    let mut html = String::new();
    html::push_html(&mut html, parser);
    html
}

fn safe_markdown_url(url: CowStr<'_>) -> CowStr<'_> {
    let text = url.trim();
    if text.chars().any(|ch| ch.is_ascii_control() || ch == '\\') {
        return CowStr::from("");
    }
    let colon = text.find(':');
    let boundary = text.find(['/', '?', '#']).unwrap_or(text.len());
    if let Some(colon) = colon.filter(|colon| *colon < boundary) {
        let scheme = &text[..colon];
        if !["http", "https", "mailto"]
            .iter()
            .any(|allowed| scheme.eq_ignore_ascii_case(allowed))
        {
            return CowStr::from("");
        }
    }
    url
}

fn render_inline_markdown(markdown: &str) -> String {
    let rendered = render_markdown(markdown);
    rendered
        .strip_prefix("<p>")
        .and_then(|body| body.strip_suffix("</p>\n"))
        .unwrap_or(&rendered)
        .to_owned()
}

const SEARCH_SCRIPT: &str = r#"const search=document.getElementById('error-search');const moduleFilter=document.getElementById('module-filter');const noMatches=document.getElementById('no-error-matches');function filterRows(){const query=search.value.trim().toLowerCase();const module=moduleFilter.value;const rows=document.querySelectorAll('[data-error-row]');let visibleCount=0;for(const row of rows){row.hidden=!row.dataset.search.includes(query)||(module!==''&&row.dataset.module!==module);if(!row.hidden)visibleCount++;}for(const section of document.querySelectorAll('[data-error-class]'))section.hidden=!Array.from(section.querySelectorAll('[data-error-row]')).some(row=>!row.hidden);for(const section of document.querySelectorAll('[data-error-crate]'))section.hidden=!Array.from(section.querySelectorAll('[data-error-class]')).some(group=>!group.hidden);noMatches.hidden=visibleCount!==0;}search.addEventListener('input',filterRows);moduleFilter.addEventListener('change',filterRows);"#;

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
        let pages = render_pages(&[entry]).unwrap();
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
    fn reserved_names_and_collisions_use_shared_unique_names() {
        let catalog: Vec<ErrorCodeSpec> = serde_json::from_value(json!([
            {"code":"INDEX", "meaning":"index"},
            {"code":"CON", "meaning":"device"},
            {"code":"a.b", "meaning":"first"},
            {"code":"a-b", "meaning":"second"}
        ]))
        .unwrap();
        let names: Vec<_> = render_pages(&catalog)
            .unwrap()
            .into_iter()
            .map(|page| page.filename)
            .collect();
        assert_eq!(
            names,
            [
                "index.html",
                "index-2.html",
                "con-2.html",
                "a-b.html",
                "a-b-2.html"
            ]
        );
    }

    #[test]
    fn error_index_embeds_hostile_catalog_losslessly() {
        let hostile = "<>&\u{2028}\u{2029}</script><!--";
        let entry: ErrorCodeSpec =
            serde_json::from_value(json!({"code":"HOSTILE", "meaning":hostile})).unwrap();
        let pages = render_pages(&[entry]).unwrap();
        let html = &pages[0].html;
        let marker = "<script id=\"docli-data\" type=\"application/json\">";
        let start = html.find(marker).unwrap() + marker.len();
        let end = start + html[start..].find("</script>").unwrap();
        let payload = &html[start..end];
        for c in ['<', '>', '&', '\u{2028}', '\u{2029}'] {
            assert!(!payload.contains(c));
        }
        let data: serde_json::Value = serde_json::from_str(payload).unwrap();
        assert_eq!(data["error_catalog"][0]["meaning"], hostile);
    }

    #[test]
    fn long_error_codes_wrap_in_headings_messages_and_lists() {
        let entry: ErrorCodeSpec = serde_json::from_value(json!({
            "code":"ERR_EXTRACT_XML_CHILD_STRUCTURE_MISMATCH_WITH_EXTRA_LONG_SUFFIX",
            "meaning":"invalid {path}",
            "severity":"error"
        }))
        .unwrap();
        let pages = render_pages(&[entry]).unwrap();
        assert!(pages.iter().all(|page| page
            .html
            .contains("h1 code,.message code,.error-index-table code{overflow-wrap:anywhere}")));
    }

    #[test]
    fn markdown_allows_safe_links_and_neutralizes_unsafe_links_and_images() {
        let entry: ErrorCodeSpec = serde_json::from_value(json!({
            "code":"SAFE", "meaning":"example", "description":
              "[ok](https://example.com) [mail](mailto:a@example.com) [relative](../guide) [fragment](#part) [bad](javascript:alert) ![bad image](data:image/png;base64,AAAA) [vb](vbscript:run)"
        })).unwrap();
        for page in render_pages(&[entry]).unwrap() {
            assert!(page.html.contains("href=\"https://example.com\""));
            assert!(page.html.contains("href=\"mailto:a@example.com\""));
            assert!(page.html.contains("href=\"../guide\""));
            assert!(page.html.contains("href=\"#part\""));
            assert!(!page.html.contains("href=\"javascript:"));
            assert!(!page.html.contains("src=\"data:"));
            assert!(!page.html.contains("href=\"vbscript:"));
        }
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
        let pages = render_pages(&catalog).unwrap();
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

    #[test]
    fn index_table_orders_columns_and_uses_message_when_description_is_empty() {
        let catalog: Vec<ErrorCodeSpec> = serde_json::from_value(json!([
            {
                "code":"ERR.DESCRIBED",
                "meaning":"fallback must not win",
                "description":"A **rendered** explanation.",
                "placeholders":[],
                "severity":"warning"
            },
            {
                "code":"ERR.FALLBACK",
                "meaning":"invalid {path}",
                "description":"   ",
                "placeholders":[{"name":"path"}],
                "severity":"error"
            }
        ]))
        .unwrap();
        let pages = render_pages(&catalog).unwrap();
        let index = &pages[0].html;
        let severity = index.find("<th scope=\"col\">Severity</th>").unwrap();
        let code = index.find("<th scope=\"col\">Code</th>").unwrap();
        let description = index.find("<th scope=\"col\">Description</th>").unwrap();
        assert!(severity < code && code < description);
        assert!(index.contains("<strong>rendered</strong> explanation."));
        assert!(index.contains("invalid <code class=\"error-placeholder\">{path}</code>"));
        assert!(index.contains("data-error-row data-module=\"Unspecified module\""));
    }
}
