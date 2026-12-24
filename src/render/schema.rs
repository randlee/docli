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

#[derive(serde::Serialize)]
pub(crate) struct HistoryEntry {
    pub label: String,
    pub report: crate::diff::report::DiffReport,
}

/// Build all names once, reject ambiguous directories, then render from the same map.
#[cfg(test)]
pub(crate) fn render_pages(
    set: &SchemaSet,
) -> Result<(Vec<SchemaPage>, SchemaCounts), SchemaRenderError> {
    render_pages_with_history(set, &[], &[])
}

pub(crate) fn render_pages_with_history(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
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
    if !history.is_empty() {
        data.as_object_mut().unwrap().insert(
            "history".into(),
            serde_json::to_value(history).map_err(SchemaRenderError::Json)?,
        );
    }
    let data = crate::templates::embed_json(&data).map_err(SchemaRenderError::Json)?;
    let badges = HistoryBadges::build(versions, history);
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
            let badge = badges
                .tables
                .get(&(db.name.as_str().to_owned(), name.clone()))
                .map(|events| render_badges(events, "changes/"))
                .unwrap_or_default();
            write!(index, "<tr data-search=\"{}\"><td><a href=\"{}\">{}</a>{badge}</td><td>{}</td><td>{engines}</td><td>{membership}</td><td>{}</td></tr>", esc(&search), esc(&links[db.name.as_str()][&name]), esc(&name), first.columns.len(), text(first.comment.as_deref())).unwrap();
        }
        index.push_str("</tbody></table></section>");
    }
    if !history.is_empty() {
        index.push_str("<p><a href=\"changes/index.html\">Schema changes</a></p>");
        let current = table_presence(set);
        let removed: Vec<_> = badges
            .tables
            .iter()
            .filter(|(key, events)| {
                !current.contains(*key) && events.iter().any(|(kind, _)| *kind == "removed")
            })
            .collect();
        if !removed.is_empty() {
            index.push_str("<section><h2>Removed tables</h2><ul>");
            for ((db, table), events) in removed {
                write!(
                    index,
                    "<li>{}.{} {}</li>",
                    esc(db),
                    esc(table),
                    render_badges(events, "changes/")
                )
                .unwrap();
            }
            index.push_str("</ul></section>");
        }
    }
    let mut pages = vec![SchemaPage { path: "index.html".into(), html: page("Database schemas", &format!("<label>Search tables, columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label>{index}"), &data), kind: "schema-index" }];
    for db in &set.databases {
        for name in table_names(db) {
            let mut body = format!("<p><a href=\"../index.html\">All schemas</a></p><h2>{}</h2><label>Search columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label><div data-tabs><div role=\"tablist\">", esc(&name));
            if let Some(events) = badges
                .tables
                .get(&(db.name.as_str().to_owned(), name.clone()))
            {
                let at = body.find("<div data-tabs>").expect("tab container");
                body.insert_str(at, &render_badges(events, "../changes/"));
            }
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
                    render_table(
                        &mut body,
                        table,
                        db,
                        engine,
                        &links[db.name.as_str()],
                        &badges,
                    );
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
    if !history.is_empty() {
        pages.extend(render_history_pages(set, versions, history, &links, &data));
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
    badges: &HistoryBadges,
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
        let key = (
            db.name.as_str().to_owned(),
            table_key(db, engine, &table.name).to_owned(),
            engine.engine.as_str().to_owned(),
            column.name.clone(),
        );
        let badge = badges
            .columns
            .get(&key)
            .map(|v| render_badges(v, "../changes/"))
            .unwrap_or_default();
        write!(body, "<tr data-search=\"{}\"><td><code>{}</code>{badge}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&format!("{} {}", column.name, column.comment.as_deref().unwrap_or("")).to_lowercase()), esc(&column.name), esc(&column.kind), column.nullable.map(|v|v.to_string()).unwrap_or_else(||"unknown".into()), value_text(column.default.as_ref()), markers.into_iter().collect::<Vec<_>>().join(", "), text(column.comment.as_deref())).unwrap();
    }
    body.push_str("</tbody></table>");
    let logical_table = table_key(db, engine, &table.name);
    let removed_columns: Vec<_> = badges
        .columns
        .iter()
        .filter(|((database, table_name, engine_name, column), events)| {
            database == db.name.as_str()
                && table_name == logical_table
                && engine_name == engine.engine.as_str()
                && !table.columns.iter().any(|c| c.name == *column)
                && events.iter().any(|(kind, _)| *kind == "removed")
        })
        .collect();
    if !removed_columns.is_empty() {
        body.push_str("<h3>Removed columns</h3><ul>");
        for ((_, _, _, column), events) in removed_columns {
            write!(
                body,
                "<li>{}{}</li>",
                esc(column),
                render_badges(events, "../changes/")
            )
            .unwrap();
        }
        body.push_str("</ul>");
    }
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

type TableKey = (String, String);
type ColumnKey = (String, String, String, String);
type Events = Vec<(&'static str, String)>;
#[derive(Default)]
struct HistoryBadges {
    tables: BTreeMap<TableKey, Events>,
    columns: BTreeMap<ColumnKey, Events>,
}
fn table_presence(set: &SchemaSet) -> BTreeSet<TableKey> {
    set.databases
        .iter()
        .flat_map(|db| {
            table_names(db)
                .into_iter()
                .map(|t| (db.name.as_str().to_owned(), t))
        })
        .collect()
}
fn column_presence(set: &SchemaSet) -> BTreeSet<ColumnKey> {
    let mut result = BTreeSet::new();
    for db in &set.databases {
        for engine in &db.engines {
            for table in &engine.tbls.tables {
                for column in &table.columns {
                    result.insert((
                        db.name.as_str().to_owned(),
                        table_key(db, engine, &table.name).to_owned(),
                        engine.engine.as_str().to_owned(),
                        column.name.clone(),
                    ));
                }
            }
        }
    }
    result
}
fn logical_change_table(set: &SchemaSet, path: &[String]) -> Option<TableKey> {
    if path.len() < 6 || path[0] != "databases" || path[2] != "engines" || path[4] != "tables" {
        return None;
    }
    let db = set.databases.iter().find(|d| d.name.as_str() == path[1])?;
    let engine = db.engines.iter().find(|e| e.engine.as_str() == path[3])?;
    if !engine.tbls.tables.iter().any(|table| table.name == path[5]) {
        return None;
    }
    Some((path[1].clone(), table_key(db, engine, &path[5]).to_owned()))
}
impl HistoryBadges {
    fn build(versions: &[(String, SchemaSet)], history: &[HistoryEntry]) -> Self {
        let mut out = Self::default();
        for (pair, entry) in versions.windows(2).zip(history) {
            let (old, new) = (&pair[0].1, &pair[1].1);
            let (old_tables, new_tables) = (table_presence(old), table_presence(new));
            for (kind, keys) in [
                (
                    "added",
                    new_tables
                        .difference(&old_tables)
                        .cloned()
                        .collect::<Vec<_>>(),
                ),
                (
                    "removed",
                    old_tables
                        .difference(&new_tables)
                        .cloned()
                        .collect::<Vec<_>>(),
                ),
            ] {
                for key in keys {
                    out.tables
                        .entry(key)
                        .or_default()
                        .push((kind, entry.label.clone()));
                }
            }
            let (old_cols, new_cols) = (column_presence(old), column_presence(new));
            for (kind, keys) in [
                (
                    "added",
                    new_cols.difference(&old_cols).cloned().collect::<Vec<_>>(),
                ),
                (
                    "removed",
                    old_cols.difference(&new_cols).cloned().collect::<Vec<_>>(),
                ),
            ] {
                for key in keys {
                    out.columns
                        .entry(key)
                        .or_default()
                        .push((kind, entry.label.clone()));
                }
            }
            let mut changed_tables = BTreeSet::new();
            let mut changed_columns = BTreeSet::new();
            for change in &entry.report.changes {
                let path = change.path();
                let Some(key) =
                    logical_change_table(new, path).or_else(|| logical_change_table(old, path))
                else {
                    continue;
                };
                if old_tables.contains(&key) && new_tables.contains(&key) {
                    if path.len() == 6 {
                        use crate::diff::report::ChangeOp;
                        let event = match change.op() {
                            ChangeOp::Added => Some("added"),
                            ChangeOp::Removed => Some("removed"),
                            _ => None,
                        };
                        if let Some(kind) = event {
                            let events = out.tables.entry(key.clone()).or_default();
                            if !events
                                .iter()
                                .any(|(event, label)| *event == kind && *label == entry.label)
                            {
                                events.push((kind, entry.label.clone()));
                            }
                        } else {
                            changed_tables.insert(key.clone());
                        }
                    } else {
                        changed_tables.insert(key.clone());
                    }
                }
                if path.len() >= 8 && path[6] == "columns" {
                    let col = (
                        key.0.clone(),
                        key.1.clone(),
                        path[3].clone(),
                        path[7].clone(),
                    );
                    if old_cols.contains(&col) && new_cols.contains(&col) {
                        changed_columns.insert(col);
                    }
                }
            }
            for key in changed_tables {
                let events = out.tables.entry(key).or_default();
                events.retain(|(kind, _)| *kind != "changed");
                events.push(("changed", entry.label.clone()));
            }
            for key in changed_columns {
                let events = out.columns.entry(key).or_default();
                events.retain(|(kind, _)| *kind != "changed");
                events.push(("changed", entry.label.clone()));
            }
        }
        out
    }
}
fn render_badges(events: &Events, prefix: &str) -> String {
    let mut out = String::new();
    for (kind, label) in events {
        write!(
            out,
            " <span class=\"schema-badge\"><a href=\"{}{}.html\">{} in {}</a></span>",
            esc(prefix),
            slug(label),
            kind,
            esc(label)
        )
        .unwrap();
    }
    out
}
fn render_history_pages(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    links: &BTreeMap<String, BTreeMap<String, String>>,
    data: &str,
) -> Vec<SchemaPage> {
    use crate::diff::report::Compatibility;
    let mut index = String::from("<p><a href=\"../index.html\">All schemas</a></p><table><thead><tr><th>Version</th><th>Breaking</th><th>Unknown</th><th>Compatible</th></tr></thead><tbody>");
    for entry in history.iter().rev() {
        let s = &entry.report.summary;
        write!(
            index,
            "<tr><td><a href=\"{}.html\">{}</a></td><td>{}</td><td>{}</td><td>{}</td></tr>",
            slug(&entry.label),
            esc(&entry.label),
            s.breaking,
            s.unknown,
            s.compatible
        )
        .unwrap();
    }
    index.push_str("</tbody></table>");
    let mut pages = vec![SchemaPage {
        path: "changes/index.html".into(),
        html: page("Schema changes", &index, data),
        kind: "schema-changes-index",
    }];
    for (number, entry) in history.iter().enumerate() {
        let mut body = format!(
            "<p><a href=\"index.html\">All changes</a></p><p>{} → {}</p>",
            esc(&entry.report.old),
            esc(&entry.report.new)
        );
        for (name, compatibility) in [
            ("Breaking", Compatibility::Breaking),
            ("Unknown", Compatibility::Unknown),
            ("Compatible", Compatibility::Compatible),
        ] {
            write!(body, "<section><h2>{}</h2><ul>", name).unwrap();
            for change in entry
                .report
                .changes
                .iter()
                .filter(|c| c.compatibility() == compatibility)
            {
                let path = change.path();
                let title = esc(&path.join(" / "));
                let href = logical_change_table(set, path)
                    .or_else(|| logical_change_table(&versions[number + 1].1, path))
                    .or_else(|| logical_change_table(&versions[number].1, path))
                    .and_then(|(db, table)| links.get(&db).and_then(|files| files.get(&table)));
                let target = href
                    .map(|href| format!("<a href=\"../{}\">{}</a>", esc(href), title))
                    .unwrap_or(title);
                let before = change
                    .before()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "—".into());
                let after = change
                    .after()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "—".into());
                write!(body, "<li><strong>{}</strong>: {}<p>Attribute: {}</p><p>Before: <code>{}</code></p><p>After: <code>{}</code></p></li>", esc(change.rule_id()), target, esc(change.attribute().unwrap_or("—")), esc(&before), esc(&after)).unwrap();
            }
            body.push_str("</ul></section>");
        }
        pages.push(SchemaPage {
            path: format!("changes/{}.html", slug(&entry.label)).into(),
            html: page(&format!("Changes in {}", entry.label), &body, data),
            kind: "schema-changes",
        });
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema_snapshot::{SafeName, TblsSchema};

    #[test]
    fn history_escapes_unvalidated_labels_and_database_names() {
        // Public label and database validation rejects these values; this tests the renderer boundary.
        let hostile = "</script><script>window.__x=1</script><img onerror=alert(1)>&\"\u{2028}";
        let raw = serde_json::json!({"tables":[{"name":hostile,"type":"table","columns":[]}]});
        let db = |tbls| DatabaseSchema {
            name: SafeName::unchecked_for_renderer_test(hostile),
            engines: vec![EngineSnapshot {
                engine: SafeName::unchecked_for_renderer_test("sqlite"),
                source: "logical".into(),
                tbls,
            }],
            membership: None,
        };
        let old = SchemaSet {
            databases: vec![db(serde_json::from_value(raw).unwrap())],
        };
        let new = SchemaSet {
            databases: vec![db(TblsSchema::new())],
        };
        let label = format!("{hostile}-new");
        let history = [HistoryEntry {
            label: label.clone(),
            report: crate::diff::diff_schema(&old, &new, hostile, &label),
        }];
        let versions = [(hostile.to_owned(), old), (label.clone(), new.clone())];
        let (pages, _) = render_pages_with_history(&new, &versions, &history)
            .unwrap_or_else(|_| panic!("render failed"));
        assert!(pages.iter().any(|p| p.html.contains("Removed tables")));
        for page in pages {
            assert_eq!(page.html.matches("</script").count(), 2);
            assert!(!page.html.contains(hostile));
        }
    }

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
