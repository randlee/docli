//! Self-contained database reference pages. Filesystem writes belong to `ops`.
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;

use crate::render::reference_style::BASE;
use crate::schema_snapshot::{DatabaseSchema, EngineSnapshot, SchemaSet, TblsTable};
use crate::search::{reference_name, slug, RESERVED_NAMES};
use crate::templates::page::escape_html as esc;

pub(crate) struct SchemaPage {
    pub path: PathBuf,
    pub html: String,
    pub kind: &'static str,
}

pub(crate) enum SchemaRenderError {
    Collision {
        database: String,
        other: String,
        slug: String,
        file: String,
    },
    Json(serde_json::Error),
}

#[derive(serde::Serialize)]
pub(crate) struct SchemaCounts {
    pub databases: usize,
    pub tables: usize,
    pub engines: usize,
}

const SCHEMA_STYLE: &str = r#"table{width:100%;table-layout:fixed;border-collapse:collapse}th,td{text-align:left;vertical-align:top;padding:.4rem;border-bottom:1px solid var(--line);overflow-wrap:anywhere;word-break:break-word}code,pre,summary,h1,h2,h3,p,a{overflow-wrap:anywhere;word-break:break-word}pre{white-space:pre-wrap}button{padding:.4rem;margin:.2rem;border:1px solid var(--line);border-radius:.25rem;background:var(--surface);color:var(--ink)}[hidden]{display:none!important}.engine-panel{border-bottom:1px solid var(--line)}.schema-search{max-width:100%}details{margin:1rem 0}section{min-width:0}"#;
const SCRIPT: &str = r#"(()=>{const input=document.getElementById('schema-search');if(input)input.addEventListener('input',()=>{const q=input.value.toLowerCase();for(const row of document.querySelectorAll('[data-search]'))row.hidden=!row.dataset.search.includes(q)});for(const group of document.querySelectorAll('[data-tabs]')){const panels=[...group.querySelectorAll('[data-panel]')];const buttons=[...group.querySelectorAll('[data-tab]')];function select(id){for(const p of panels)p.hidden=p.dataset.panel!==id;for(const b of buttons)b.setAttribute('aria-selected',String(b.dataset.tab===id))}for(const b of buttons)b.addEventListener('click',()=>select(b.dataset.tab));if(buttons.length)select(buttons[0].dataset.tab)}})();"#;

fn text(value: Option<&str>) -> String {
    esc(value.unwrap_or(""))
}
fn value_text(value: Option<&serde_json::Value>) -> String {
    match value {
        Some(serde_json::Value::String(s)) => esc(s),
        Some(v) => esc(&v.to_string()),
        None => String::new(),
    }
}
fn table_key<'a>(db: &DatabaseSchema, engine: &EngineSnapshot, name: &'a str) -> &'a str {
    let base = name.rsplit('.').next().unwrap_or(name);
    if base == name {
        return name;
    }
    let unqualified_exists = db
        .engines
        .iter()
        .any(|e| e.tbls.tables.iter().any(|t| t.name == base))
        || db
            .membership
            .as_ref()
            .is_some_and(|m| m.shared.iter().any(|s| s == base));
    let matches = engine
        .tbls
        .tables
        .iter()
        .filter(|t| t.name.rsplit('.').next() == Some(base))
        .count();
    if unqualified_exists && matches == 1 {
        base
    } else {
        name
    }
}
fn table_names(db: &DatabaseSchema) -> BTreeSet<String> {
    db.engines
        .iter()
        .flat_map(|e| {
            e.tbls
                .tables
                .iter()
                .map(|t| table_key(db, e, &t.name).to_owned())
        })
        .collect()
}
fn table_for<'a>(
    db: &DatabaseSchema,
    engine: &'a EngineSnapshot,
    name: &str,
) -> Option<&'a TblsTable> {
    engine
        .tbls
        .tables
        .iter()
        .find(|t| table_key(db, engine, &t.name) == name)
}
fn shared(db: &DatabaseSchema, name: &str) -> bool {
    db.membership.as_ref().is_some_and(|m| {
        m.shared.iter().any(|s| {
            name == s
                || name
                    .strip_suffix(s)
                    .is_some_and(|prefix| prefix.ends_with('.'))
        })
    })
}

/// Build all names once, reject ambiguous directories, then render from the same map.
pub(crate) fn render_pages(
    set: &SchemaSet,
) -> Result<(Vec<SchemaPage>, SchemaCounts), SchemaRenderError> {
    let mut db_slugs = BTreeMap::<String, String>::new();
    let mut links = BTreeMap::<String, BTreeMap<String, String>>::new();
    for db in &set.databases {
        let directory = slug(db.name.as_str());
        if let Some(other) = db_slugs.insert(directory.clone(), db.name.as_str().to_owned()) {
            return Err(SchemaRenderError::Collision {
                database: db.name.as_str().into(),
                other,
                slug: directory,
                file: db
                    .engines
                    .first()
                    .map(|e| e.source.clone())
                    .unwrap_or_default(),
            });
        }
        let mut used: BTreeSet<String> = RESERVED_NAMES
            .iter()
            .copied()
            .chain(["index", "changes"])
            .map(str::to_owned)
            .collect();
        let files = table_names(db)
            .into_iter()
            .map(|name| {
                let file = format!("{directory}/{}.html", reference_name(&name, "t", &mut used));
                (name, file)
            })
            .collect();
        links.insert(db.name.as_str().into(), files);
    }
    let mut data = serde_json::to_value(set).map_err(SchemaRenderError::Json)?;
    data.as_object_mut()
        .expect("SchemaSet serializes as an object")
        .insert(
            "hrefs".into(),
            serde_json::to_value(&links).map_err(SchemaRenderError::Json)?,
        );
    let data = crate::templates::embed_json(&data).map_err(SchemaRenderError::Json)?;
    let mut index = String::new();
    for db in &set.databases {
        write!(index, "<section><h2>{}</h2><p>Engines: {}</p><table><thead><tr><th>Table</th><th>Columns</th><th>Engines</th><th>Membership</th><th>Comment</th></tr></thead><tbody>", esc(db.name.as_str()), db.engines.iter().map(|e| esc(e.engine.as_str())).collect::<Vec<_>>().join(", ")).unwrap();
        for name in table_names(db) {
            let present: Vec<_> = db
                .engines
                .iter()
                .filter_map(|e| table_for(db, e, &name).map(|t| (e, t)))
                .collect();
            let (_, first) = present[0];
            let engines = present
                .iter()
                .map(|(e, _)| esc(e.engine.as_str()))
                .collect::<Vec<_>>()
                .join(", ");
            let search =
                present
                    .iter()
                    .flat_map(|(_, t)| {
                        std::iter::once(t.name.as_str())
                            .chain(std::iter::once(t.comment.as_deref().unwrap_or("")))
                            .chain(t.columns.iter().flat_map(|c| {
                                [c.name.as_str(), c.comment.as_deref().unwrap_or("")]
                            }))
                    })
                    .collect::<Vec<_>>()
                    .join(" ")
                    .to_lowercase();
            let membership = if shared(db, &name) {
                "shared"
            } else if present.len() < db.engines.len() {
                "engine-specific"
            } else {
                "all engines"
            };
            write!(index, "<tr data-search=\"{}\"><td><a href=\"{}\">{}</a></td><td>{}</td><td>{engines}</td><td>{membership}</td><td>{}</td></tr>", esc(&search), esc(&links[db.name.as_str()][&name]), esc(&name), first.columns.len(), text(first.comment.as_deref())).unwrap();
        }
        index.push_str("</tbody></table></section>");
    }
    let mut pages = vec![SchemaPage { path: "index.html".into(), html: page("Database schemas", &format!("<label>Search tables, columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label>{index}"), &data), kind: "schema-index" }];
    for db in &set.databases {
        for name in table_names(db) {
            let mut body = format!("<p><a href=\"../index.html\">All schemas</a></p><h2>{}</h2><label>Search columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label><div data-tabs><div role=\"tablist\">", esc(&name));
            for (idx, engine) in db.engines.iter().enumerate() {
                if table_for(db, engine, &name).is_some() {
                    write!(body, "<button type=\"button\" role=\"tab\" data-tab=\"e{idx}\" aria-selected=\"false\">{}</button>", esc(engine.engine.as_str())).unwrap();
                }
            }
            body.push_str("</div>");
            for (idx, engine) in db.engines.iter().enumerate() {
                if let Some(table) = table_for(db, engine, &name) {
                    write!(
                        body,
                        "<section class=\"engine-panel\" data-panel=\"e{idx}\"><h3>{}</h3>",
                        esc(engine.engine.as_str())
                    )
                    .unwrap();
                    render_table(&mut body, table, db, engine, &links[db.name.as_str()]);
                    body.push_str("</section>");
                } else {
                    write!(
                        body,
                        "<p>not present in {}</p>",
                        esc(engine.engine.as_str())
                    )
                    .unwrap();
                }
            }
            body.push_str("</div>");
            pages.push(SchemaPage {
                path: links[db.name.as_str()][&name].clone().into(),
                html: page(&name, &body, &data),
                kind: "schema-table",
            });
        }
    }
    let counts = SchemaCounts {
        databases: set.databases.len(),
        tables: links.values().map(BTreeMap::len).sum(),
        engines: set.databases.iter().map(|db| db.engines.len()).sum(),
    };
    Ok((pages, counts))
}

fn page(title: &str, body: &str, data: &str) -> String {
    format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title><style>{BASE}{SCHEMA_STYLE}</style></head><body><header><h1>{}</h1></header><main>{body}</main><script id=\"docli-data\" type=\"application/json\">{data}</script><script>{SCRIPT}</script></body></html>", esc(title), esc(title))
}

fn render_table(
    body: &mut String,
    table: &TblsTable,
    db: &DatabaseSchema,
    engine: &EngineSnapshot,
    links: &BTreeMap<String, String>,
) {
    if let Some(comment) = &table.comment {
        write!(body, "<p>{}</p>", esc(comment)).unwrap();
    }
    body.push_str("<h3>Columns</h3><table><thead><tr><th>Name</th><th>Type</th><th>Nullable</th><th>Default</th><th>Keys</th><th>Comment</th></tr></thead><tbody>");
    for column in &table.columns {
        let mut markers = BTreeSet::new();
        for c in &table.constraints {
            if c.columns.contains(&column.name) {
                let kind = c.kind.to_ascii_uppercase();
                if kind.contains("PRIMARY") {
                    markers.insert("PK");
                }
                if kind.contains("FOREIGN") {
                    markers.insert("FK");
                }
                if kind.contains("UNIQUE") {
                    markers.insert("unique");
                }
            }
        }
        for i in &table.indexes {
            if i.columns.contains(&column.name)
                && i.def
                    .as_deref()
                    .is_some_and(|d| d.to_ascii_uppercase().contains("UNIQUE"))
            {
                markers.insert("unique");
            }
        }
        for r in &engine.tbls.relations {
            if r.table == table.name && r.columns.contains(&column.name) {
                markers.insert("FK");
            }
        }
        write!(body, "<tr data-search=\"{}\"><td><code>{}</code></td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&format!("{} {}", column.name, column.comment.as_deref().unwrap_or("")).to_lowercase()), esc(&column.name), esc(&column.kind), column.nullable.map(|v|v.to_string()).unwrap_or_else(||"unknown".into()), value_text(column.default.as_ref()), markers.into_iter().collect::<Vec<_>>().join(", "), text(column.comment.as_deref())).unwrap();
    }
    body.push_str("</tbody></table>");
    for (label, entries) in [
        (
            "Indexes",
            table
                .indexes
                .iter()
                .map(|i| {
                    format!(
                        "{}: {} — columns: {} {}",
                        i.name,
                        i.def.as_deref().unwrap_or(""),
                        i.columns.join(", "),
                        i.comment.as_deref().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>(),
        ),
        (
            "Constraints",
            table
                .constraints
                .iter()
                .map(|c| {
                    format!(
                        "{}: {} — {} — columns: {} — references: {} ({})",
                        c.name,
                        c.kind,
                        c.def.as_deref().unwrap_or(""),
                        c.columns.join(", "),
                        c.referenced_table.as_deref().unwrap_or(""),
                        c.referenced_columns.join(", ")
                    )
                })
                .collect(),
        ),
        (
            "Triggers",
            table
                .triggers
                .iter()
                .map(|t| {
                    format!(
                        "{}: {} {}",
                        t.name,
                        t.def.as_deref().unwrap_or(""),
                        t.comment.as_deref().unwrap_or("")
                    )
                })
                .collect(),
        ),
    ] {
        write!(body, "<h3>{label}</h3><ul>").unwrap();
        for entry in entries {
            write!(body, "<li>{}</li>", esc(&entry)).unwrap();
        }
        body.push_str("</ul>");
    }
    body.push_str("<h3>Relations</h3><ul>");
    for relation in &engine.tbls.relations {
        let parent = relation.parent_table.as_deref().unwrap_or("");
        let directions = [
            (relation.table == table.name, "outgoing", parent),
            (parent == table.name, "incoming", relation.table.as_str()),
        ];
        for (_, direction, other) in directions.into_iter().filter(|(matches, _, _)| *matches) {
            if let Some(href) = links.get(table_key(db, engine, other)) {
                let file = href.rsplit('/').next().unwrap_or(href);
                write!(
                    body,
                    "<li>{direction}: <a href=\"{}\">{}</a> — {}</li>",
                    esc(file),
                    esc(other),
                    esc(&relation.def)
                )
                .unwrap();
            } else {
                write!(
                    body,
                    "<li>{direction}: {} — {}</li>",
                    esc(other),
                    esc(&relation.def)
                )
                .unwrap();
            }
        }
    }
    body.push_str("</ul>");
    if let Some(ddl) = &table.def {
        write!(
            body,
            "<details><summary>DDL</summary><pre>{}</pre></details>",
            esc(ddl)
        )
        .unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_snapshot::{SafeName, TblsSchema};

    #[test]
    fn renderer_escapes_unvalidated_internal_inputs() {
        // These values cannot pass the public SafeName, tbls schema, or relation validation.
        let hostile = "</script><script>window.__x=1</script><img onerror=alert(1)>&\"\u{2028}";
        let mut raw: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/schema/hostile/sqlite.tbls.json"
        ))
        .unwrap();
        raw["tables"][0]["columns"][0]["default"] = serde_json::json!({"x": hostile});
        raw["relations"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({"table":"target", "parent_table":hostile, "def":hostile}));
        // Make the final relation unlinked at this boundary, without modifying the valid fixture.
        raw["relations"][2]["parent_table"] = serde_json::json!(format!("unlinked-{hostile}"));
        let snapshot: TblsSchema = serde_json::from_value(raw).unwrap();
        let missing_engine = format!("{hostile}-missing");
        let db = DatabaseSchema {
            name: SafeName::unchecked_for_renderer_test(hostile),
            engines: vec![
                EngineSnapshot {
                    engine: SafeName::unchecked_for_renderer_test(hostile),
                    source: "logical".into(),
                    tbls: snapshot,
                },
                EngineSnapshot {
                    engine: SafeName::unchecked_for_renderer_test(&missing_engine),
                    source: "missing".into(),
                    tbls: serde_json::from_value(serde_json::json!({"tables":[]})).unwrap(),
                },
            ],
            membership: None,
        };
        let (pages, _) = render_pages(&SchemaSet {
            databases: vec![db],
        })
        .unwrap_or_else(|_| panic!("render failed"));
        let missing_notice = format!("<p>not present in {}</p>", esc(&missing_engine));
        assert!(pages.iter().any(|page| page.html.contains(&missing_notice)));
        for page in pages {
            assert_eq!(
                page.html.matches("</script").count(),
                2,
                "{}",
                page.path.display()
            );
            assert!(!page.html.contains(hostile));
            assert!(
                !page.html.contains("<img onerror"),
                "{}",
                page.path.display()
            );
        }
    }
}
