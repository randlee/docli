//! Self-contained database reference pages. Filesystem writes belong to `ops`.
mod diagram;
mod release;
mod table;
use diagram::relationship_diagram;
use release::render_history_pages;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::PathBuf;

use crate::schema_snapshot::{DatabaseSchema, EngineSnapshot, SchemaSet, TblsTable};
use crate::search::{reference_name, slug};
use crate::templates::page::escape_html as esc;

pub(crate) struct SchemaPage {
    pub path: PathBuf,
    pub html: String,
    pub kind: SchemaPageKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum SchemaPageKind {
    Index,
    Table,
    RemovedTable,
    ChangesIndex,
    Changes,
}
impl SchemaPageKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Index => "schema-index",
            Self::Table => "schema-table",
            Self::RemovedTable => "schema-removed-table",
            Self::ChangesIndex => "schema-changes-index",
            Self::Changes => "schema-changes",
        }
    }
}

pub(crate) enum SchemaRenderError {
    Collision {
        database: String,
        other: String,
        slug: String,
        file: String,
    },
    Json(serde_json::Error),
    Shell(crate::contract::ErrorBody),
}

#[derive(serde::Serialize)]
pub(crate) struct SchemaCounts {
    pub databases: usize,
    pub tables: usize,
    pub engines: usize,
}

const SCHEMA_STYLE: &str = r#"table{width:100%;table-layout:fixed;border-collapse:collapse}th,td{text-align:left;vertical-align:top;padding:.4rem;border-bottom:1px solid var(--border);overflow-wrap:anywhere;word-break:break-word}code,pre,summary,h1,h2,h3,p,a{overflow-wrap:anywhere;word-break:break-word}pre{white-space:pre-wrap}button{padding:.4rem;margin:.2rem;border:1px solid var(--border);border-radius:.25rem;background:var(--bg);color:var(--fg)}button[aria-selected=true]{background:var(--accent);color:var(--bg)}[hidden]{display:none!important}.engine-panel{border-bottom:1px solid var(--border)}.schema-search{max-width:100%}details{margin:1rem 0}section{min-width:0}.stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(9rem,1fr));gap:.75rem}.stats b{display:block;font-size:1.4rem}.pill,.key{display:inline-block;border:1px solid var(--border);border-radius:.4rem;padding:0 .3rem;font-size:.78rem}.key{font-weight:700;margin-right:.25rem}.note,.rule{color:var(--muted);font-size:.85rem}.timeline{padding-left:1.25rem}.dot{margin-left:.2rem}.dot.breaking{color:var(--accent)}.dot.review{color:var(--fg)}.dot.compatible{color:var(--muted)}.relationship-diagram svg{max-width:100%}.schema-overview th:first-child{width:28%}.schema-overview th:nth-child(2){width:24%}.schema-overview th:nth-child(3){width:10%}.schema-overview th:nth-child(4){width:23%}.schema-overview th:nth-child(5){width:15%}"#;
const TAB_START: &str = "<div data-tabs><div role=\"tablist\">";
const SCRIPT: &str = r#"(()=>{const input=document.getElementById('schema-search');if(input)input.addEventListener('input',()=>{const q=input.value.toLowerCase();for(const row of document.querySelectorAll('[data-search],.searchable'))row.hidden=!((row.dataset.search||'')+' '+row.textContent.toLowerCase()).includes(q)});for(const group of document.querySelectorAll('[data-tabs]')){const panels=[...group.querySelectorAll('[data-panel]')];const buttons=[...group.querySelectorAll('[data-tab]')];function select(id){for(const p of panels)p.hidden=p.dataset.panel!==id;for(const b of buttons)b.setAttribute('aria-selected',String(b.dataset.tab===id))}for(const b of buttons)b.addEventListener('click',()=>select(b.dataset.tab));if(buttons.length)select(buttons[0].dataset.tab)}})();"#;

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

#[cfg(test)]
pub(crate) fn render_pages_with_history(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
) -> Result<(Vec<SchemaPage>, SchemaCounts), SchemaRenderError> {
    render_pages_with_history_style(
        set,
        versions,
        history,
        &crate::render::reference_style::default_style(),
        None,
    )
}

pub(crate) fn render_pages_with_history_style(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    style: &str,
    root_page: Option<&str>,
) -> Result<(Vec<SchemaPage>, SchemaCounts), SchemaRenderError> {
    let links = build_links(set)?;
    let data = schema_data(set, history, &links)?;
    let badges = HistoryBadges::build(versions, history);
    let removed_links = build_removed_links(set, &badges);
    let index = render_overview(set, versions, history, &links, &removed_links, &badges);
    let mut pages = render_current_pages(set, versions, history, &links, &badges, &data, &index);
    if !history.is_empty() {
        pages.extend(render_history_pages(
            set,
            versions,
            history,
            &links,
            &removed_links,
            &data,
        ));
    }
    pages.extend(render_removed_pages(
        versions,
        history,
        &removed_links,
        &data,
    ));
    apply_shells(
        &mut pages,
        set,
        history,
        &links,
        &removed_links,
        style,
        root_page,
    )?;
    let counts = SchemaCounts {
        databases: set.databases.len(),
        tables: links.values().map(BTreeMap::len).sum(),
        engines: set.databases.iter().map(|db| db.engines.len()).sum(),
    };
    Ok((pages, counts))
}

type Links = BTreeMap<String, BTreeMap<String, String>>;
fn build_links(set: &SchemaSet) -> Result<Links, SchemaRenderError> {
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
        let mut used: BTreeSet<String> = crate::search::schema_reserved_names()
            .into_iter()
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
    Ok(links)
}
fn schema_data(
    set: &SchemaSet,
    history: &[HistoryEntry],
    links: &Links,
) -> Result<String, SchemaRenderError> {
    let mut data = serde_json::to_value(set).map_err(SchemaRenderError::Json)?;
    data.as_object_mut()
        .expect("SchemaSet serializes as an object")
        .insert(
            "hrefs".into(),
            serde_json::to_value(links).map_err(SchemaRenderError::Json)?,
        );
    if !history.is_empty() {
        data.as_object_mut().unwrap().insert(
            "history".into(),
            serde_json::to_value(history).map_err(SchemaRenderError::Json)?,
        );
    }
    embed_schema_data(&data)
}

fn embed_schema_data(value: &impl serde::Serialize) -> Result<String, SchemaRenderError> {
    crate::templates::embed_json(value).map_err(SchemaRenderError::Json)
}
fn build_removed_links(set: &SchemaSet, badges: &HistoryBadges) -> BTreeMap<TableKey, String> {
    let current_tables = table_presence(set);
    let mut removed_links = BTreeMap::new();
    let mut removed_used = BTreeMap::<String, BTreeSet<String>>::new();
    for (key, events) in &badges.tables {
        if !current_tables.contains(key)
            && events.iter().any(|(kind, _)| *kind == EventKind::Removed)
        {
            let used = removed_used.entry(slug(&key.0)).or_default();
            let target = format!(
                "removed/{}/{}.html",
                slug(&key.0),
                reference_name(&key.1, "t", used)
            );
            removed_links.insert(key.clone(), target);
        }
    }
    removed_links
}
fn render_overview(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    links: &Links,
    removed_links: &BTreeMap<TableKey, String>,
    badges: &HistoryBadges,
) -> String {
    let relationships = set
        .databases
        .iter()
        .flat_map(|db| {
            db.engines.iter().flat_map(move |engine| {
                engine.tbls.relations.iter().filter_map(move |r| {
                    r.parent_table.as_ref().map(|parent| {
                        (
                            db.name.as_str().to_owned(),
                            table_key(db, engine, parent).to_owned(),
                            table_key(db, engine, &r.table).to_owned(),
                        )
                    })
                })
            })
        })
        .collect::<BTreeSet<_>>()
        .len();
    let breaking = history
        .iter()
        .map(|entry| entry.report.summary.breaking)
        .sum::<usize>();
    let mut index = format!("<div class=\"stats\"><div class=\"card\"><b>{}</b> tables</div><div class=\"card\"><b>{}</b> relationships</div><div class=\"card\"><b>{}</b> breaking changes</div><div class=\"card\"><b>{}</b> removed tables</div><div class=\"card\"><b>{}</b> releases</div></div>", links.values().map(BTreeMap::len).sum::<usize>(), relationships, breaking, removed_links.len(), versions.len());
    if versions.is_empty() {
        index.push_str("<p class=\"note\">No history labels provided; pass --schema-history and --schema-label to show releases.</p>");
    }
    for db in &set.databases {
        render_database_overview(&mut index, db, set.databases.len() > 1, links, badges);
    }
    if !history.is_empty() {
        render_removed_overview(&mut index, set, removed_links, badges);
    }
    index
}
fn render_database_overview(
    index: &mut String,
    db: &DatabaseSchema,
    multiple_databases: bool,
    links: &Links,
    badges: &HistoryBadges,
) {
    let label = if multiple_databases {
        format!("{} relationships", db.name.as_str())
    } else {
        "Relationships".into()
    };
    index.push_str(&relationship_diagram(db, &links[db.name.as_str()], &label));
    write!(index, "<section><h2>{}</h2><p>Engines: {}</p><table class=\"schema-overview\"><thead><tr><th>Table</th><th>Primary key</th><th>Columns</th><th>Availability</th><th>Last changed</th></tr></thead><tbody>", esc(db.name.as_str()), db.engines.iter().map(|e| esc(e.engine.as_str())).collect::<Vec<_>>().join(", ")).unwrap();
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
        let search = present
            .iter()
            .flat_map(|(_, t)| {
                std::iter::once(t.comment.as_deref().unwrap_or("")).chain(
                    t.columns
                        .iter()
                        .flat_map(|c| [c.name.as_str(), c.comment.as_deref().unwrap_or("")]),
                )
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
        let keys: Vec<_> = present
            .iter()
            .filter_map(|(engine, table)| {
                table
                    .constraints
                    .iter()
                    .find(|c| c.kind.eq_ignore_ascii_case("PRIMARY KEY"))
                    .map(|c| (engine.engine.as_str(), c.columns.join(", ")))
            })
            .collect();
        let primary = if keys
            .iter()
            .map(|(_, columns)| columns)
            .collect::<BTreeSet<_>>()
            .len()
            <= 1
        {
            keys.first()
                .map(|(_, columns)| esc(columns))
                .unwrap_or_default()
        } else {
            keys.iter()
                .map(|(engine, columns)| format!("{}: {}", esc(engine), esc(columns)))
                .collect::<Vec<_>>()
                .join("; ")
        };
        let last = badges
            .tables
            .get(&(db.name.as_str().to_owned(), name.clone()))
            .and_then(|events| events.last())
            .map(|(_, label)| {
                format!(
                    "<a href=\"changes/{}.html\">{}</a>",
                    slug(label),
                    esc(label)
                )
            })
            .unwrap_or_default();
        write!(index, "<tr data-search=\"{}\"><td><a href=\"{}\">{}</a></td><td>{primary}</td><td>{}</td><td>{membership} · {engines}</td><td>{last}</td></tr>", esc(&search), esc(&links[db.name.as_str()][&name]), esc(&name), first.columns.len()).unwrap();
    }
    index.push_str("</tbody></table></section>");
}
fn render_removed_overview(
    index: &mut String,
    set: &SchemaSet,
    removed_links: &BTreeMap<TableKey, String>,
    badges: &HistoryBadges,
) {
    index.push_str("<p><a href=\"changes/index.html\">Schema changes</a></p>");
    let current = table_presence(set);
    let removed: Vec<_> = badges
        .tables
        .iter()
        .filter(|(key, events)| {
            !current.contains(*key) && events.iter().any(|(kind, _)| *kind == EventKind::Removed)
        })
        .collect();
    if !removed.is_empty() {
        index.push_str("<section><h2>Removed tables</h2><ul>");
        for ((db, table), events) in removed {
            write!(
                index,
                "<li><a href=\"{}\">{}.{}</a> {}</li>",
                esc(&removed_links[&(db.clone(), table.clone())]),
                esc(db),
                esc(table),
                render_badges(events, "changes/")
            )
            .unwrap();
        }
        index.push_str("</ul></section>");
    }
}

fn render_current_pages(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    links: &Links,
    badges: &HistoryBadges,
    data: &str,
    index: &str,
) -> Vec<SchemaPage> {
    let mut pages = vec![SchemaPage {
        path: "index.html".into(),
        html: page("Database schemas", index, data),
        kind: SchemaPageKind::Index,
    }];
    for db in &set.databases {
        for name in table_names(db) {
            let mut body = format!(
                "<p><a href=\"../index.html\">All schemas</a></p><h2>{}</h2>",
                esc(&name)
            );
            if let Some(events) = badges
                .tables
                .get(&(db.name.as_str().to_owned(), name.clone()))
            {
                let badge = render_badges(events, "../changes/");
                let last_added = events
                    .iter()
                    .rposition(|(kind, _)| *kind == EventKind::Added);
                let lifecycle = last_added
                    .map(|i| {
                        let recreated = events[..i]
                            .iter()
                            .any(|(kind, _)| *kind == EventKind::Removed);
                        format!(
                            " <span class=\"pill\">{} {}</span>",
                            if recreated { "re-created in" } else { "since" },
                            esc(&events[i].1)
                        )
                    })
                    .unwrap_or_default();
                body.push_str(&format!("{lifecycle}{badge}"));
            } else if let Some((label, _)) = versions.first() {
                body.push_str(&format!(
                    " <span class=\"pill\">since {} or earlier</span>",
                    esc(label)
                ));
            }
            body.push_str(TAB_START);
            table::render_engine_tabs(&mut body, db, &name, &links[db.name.as_str()], badges, true);
            body.push_str(&table_timeline(
                db.name.as_str(),
                &name,
                versions,
                history,
                "../changes/",
            ));
            pages.push(SchemaPage {
                path: links[db.name.as_str()][&name].clone().into(),
                html: page(&name, &body, data),
                kind: SchemaPageKind::Table,
            });
        }
    }
    pages
}
fn render_removed_pages(
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    removed_links: &BTreeMap<TableKey, String>,
    data: &str,
) -> Vec<SchemaPage> {
    let mut pages = Vec::new();
    for ((database, name), target) in removed_links {
        if let Some((label, db)) = versions.iter().rev().find_map(|(label, snapshot)| {
            snapshot
                .databases
                .iter()
                .find(|db| {
                    db.name.as_str() == database
                        && db
                            .engines
                            .iter()
                            .any(|engine| table_for(db, engine, name).is_some())
                })
                .map(|db| (label, db))
        }) {
            let mut body = format!("<p><a href=\"../../index.html\">All schemas</a></p><h2>{}</h2><p>Removed; last present in {}</p>{TAB_START}", esc(name), esc(label));
            table::render_engine_tabs(
                &mut body,
                db,
                name,
                &BTreeMap::new(),
                &HistoryBadges::default(),
                false,
            );
            body.push_str(&table_timeline(
                database,
                name,
                versions,
                history,
                "../../changes/",
            ));
            pages.push(SchemaPage {
                path: target.into(),
                html: page(name, &body, data),
                kind: SchemaPageKind::RemovedTable,
            });
        }
    }
    pages
}
fn apply_shells(
    pages: &mut [SchemaPage],
    set: &SchemaSet,
    history: &[HistoryEntry],
    links: &Links,
    removed_links: &BTreeMap<TableKey, String>,
    style: &str,
    root_page: Option<&str>,
) -> Result<(), SchemaRenderError> {
    for item in pages {
        let current = item.path.to_string_lossy().replace('\\', "/");
        let prefix = "../".repeat(item.path.components().count().saturating_sub(1));
        let nav = schema_navigation(set, history, links, removed_links, &current, &prefix);
        let search = "<label class=\"search\">Search <input id=\"schema-search\" type=\"search\" autocomplete=\"off\" placeholder=\"tables and columns\"></label>";
        item.html = crate::render::reference_style::shell(
            &item.html,
            style,
            SCHEMA_STYLE,
            &nav,
            &root_page
                .map(|page| format!("{prefix}../{page}"))
                .unwrap_or_else(|| format!("{prefix}index.html")),
            search,
        )
        .map_err(SchemaRenderError::Shell)?;
    }
    Ok(())
}

fn schema_navigation(
    set: &SchemaSet,
    history: &[HistoryEntry],
    links: &BTreeMap<String, BTreeMap<String, String>>,
    removed_links: &BTreeMap<TableKey, String>,
    current: &str,
    prefix: &str,
) -> String {
    fn link(out: &mut String, current: &str, prefix: &str, target: &str, label: &str, extra: &str) {
        let active = if target == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        write!(
            out,
            "<a href=\"{}{}\"{} class=\"searchable\"><span>{}</span>{}</a>",
            esc(prefix),
            esc(target),
            active,
            esc(label),
            extra
        )
        .unwrap();
    }
    let mut nav = String::new();
    link(&mut nav, current, prefix, "index.html", "Overview", "");
    nav.push_str("<h2>Tables</h2>");
    for db in &set.databases {
        if set.databases.len() > 1 {
            write!(nav, "<h3>{}</h3>", esc(db.name.as_str())).unwrap();
        }
        for (name, target) in &links[db.name.as_str()] {
            link(&mut nav, current, prefix, target, name, "");
        }
    }
    if !history.is_empty() {
        nav.push_str("<h2>Releases</h2>");
        link(
            &mut nav,
            current,
            prefix,
            "changes/index.html",
            "All releases",
            "",
        );
        for entry in history.iter().rev() {
            let summary = &entry.report.summary;
            let mut dots = String::new();
            if summary.breaking > 0 {
                dots.push_str(
                    "<span class=\"dot breaking\" aria-label=\"breaking changes\">●</span>",
                );
            }
            if summary.unknown > 0 {
                dots.push_str("<span class=\"dot review\" aria-label=\"needs review\">●</span>");
            }
            if summary.compatible > 0 {
                dots.push_str(
                    "<span class=\"dot compatible\" aria-label=\"compatible changes\">●</span>",
                );
            }
            link(
                &mut nav,
                current,
                prefix,
                &format!("changes/{}.html", slug(&entry.label)),
                &entry.label,
                &dots,
            );
        }
    }
    if !removed_links.is_empty() {
        nav.push_str("<h2>Removed tables</h2>");
        for ((database, name), target) in removed_links {
            let label = if set.databases.len() > 1 {
                format!("{database}.{name}")
            } else {
                name.clone()
            };
            link(&mut nav, current, prefix, target, &label, "");
        }
    }
    nav
}

fn page(title: &str, body: &str, data: &str) -> String {
    let document_end = crate::render::reference_style::DOCUMENT_END;
    format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{}</title></head><body><header><h1>{}</h1></header><main>{body}</main><script id=\"docli-data\" type=\"application/json\">{data}</script><script>{SCRIPT}</script>{document_end}", esc(title), esc(title))
}

type TableKey = (String, String);
type ColumnKey = (String, String, String, String);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EventKind {
    Added,
    Removed,
    Changed,
}
impl std::fmt::Display for EventKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Changed => "changed",
        })
    }
}
type Events = Vec<(EventKind, String)>;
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
                    EventKind::Added,
                    new_tables
                        .difference(&old_tables)
                        .cloned()
                        .collect::<Vec<_>>(),
                ),
                (
                    EventKind::Removed,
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
                    EventKind::Added,
                    new_cols.difference(&old_cols).cloned().collect::<Vec<_>>(),
                ),
                (
                    EventKind::Removed,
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
                            ChangeOp::Added => Some(EventKind::Added),
                            ChangeOp::Removed => Some(EventKind::Removed),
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
                events.retain(|(kind, _)| *kind != EventKind::Changed);
                events.push((EventKind::Changed, entry.label.clone()));
            }
            for key in changed_columns {
                let events = out.columns.entry(key).or_default();
                events.retain(|(kind, _)| *kind != EventKind::Changed);
                events.push((EventKind::Changed, entry.label.clone()));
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
fn describe_change(change: &crate::diff::report::Change) -> String {
    use crate::diff::report::ChangeOp;
    let path = change.path();
    let (noun, name) = if path.len() >= 8 {
        (
            match path[6].as_str() {
                "columns" => "Column",
                "constraints" => "Constraint",
                "indexes" => "Index",
                "triggers" => "Trigger",
                "unique" => "Unique constraint",
                _ => "Item",
            },
            Some(path[7].as_str()),
        )
    } else if path.len() >= 6 {
        ("Table", None)
    } else if path.len() >= 4 {
        ("Engine", Some(path[3].as_str()))
    } else {
        ("Database", path.get(1).map(String::as_str))
    };
    let name = name
        .filter(|v| !v.is_empty() && *v != "-")
        .map(|v| format!(" <code>{}</code>", esc(v)))
        .unwrap_or_default();
    let operation = match change.op() {
        ChangeOp::Added => "added",
        ChangeOp::Removed => "removed",
        _ => "changed",
    };
    let attribute = change
        .attribute()
        .map(|v| format!(" {}", esc(v)))
        .unwrap_or_default();
    let value = |v: Option<&serde_json::Value>| {
        v.map(|v| match v {
            serde_json::Value::String(s) => s.clone(),
            _ => v.to_string(),
        })
        .map(|v| format!("<code>{}</code>", esc(&v)))
        .unwrap_or_else(|| "<span class=\"muted\">none</span>".into())
    };
    let detail = if change.op() == ChangeOp::Modified {
        format!(": {} → {}", value(change.before()), value(change.after()))
    } else {
        String::new()
    };
    let engine = path
        .get(3)
        .filter(|_| path.len() >= 6)
        .map(|v| format!("<span class=\"meta\">{}</span>: ", esc(v)))
        .unwrap_or_default();
    format!(
        "{engine}{noun}{name}{attribute} {operation}{detail}. <small class=\"rule\">{}</small>",
        esc(change.rule_id())
    )
}
fn table_timeline(
    database: &str,
    name: &str,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    change_prefix: &str,
) -> String {
    let mut body = String::new();
    for (number, entry) in history.iter().enumerate().rev() {
        let changes: Vec<_> = entry
            .report
            .changes
            .iter()
            .filter(|change| {
                let path = change.path();
                versions
                    .get(number + 1)
                    .and_then(|v| logical_change_table(&v.1, path))
                    .or_else(|| {
                        versions
                            .get(number)
                            .and_then(|v| logical_change_table(&v.1, path))
                    })
                    .is_some_and(|key| key.0 == database && key.1 == name)
            })
            .collect();
        if changes.is_empty() {
            continue;
        }
        if body.is_empty() {
            body.push_str("<section><h3>History</h3><ol class=\"timeline\">");
        }
        write!(
            body,
            "<li><a href=\"{}{}.html\">{}</a><ul>",
            esc(change_prefix),
            slug(&entry.label),
            esc(&entry.label)
        )
        .unwrap();
        for change in changes {
            write!(body, "<li>{}</li>", describe_change(change)).unwrap();
        }
        body.push_str("</ul></li>");
    }
    if !body.is_empty() {
        body.push_str("</ol></section>");
    }
    body
}

#[cfg(test)]
mod tests {
    #[test]
    fn schema_serialization_error_reaches_the_renderer_caller() {
        // Snapshot JSON values always serialize, so this failure cannot be driven through ops::generate.
        struct Fails;
        impl serde::Serialize for Fails {
            fn serialize<S: serde::Serializer>(&self, _: S) -> Result<S::Ok, S::Error> {
                Err(serde::ser::Error::custom("schema serialization failed"))
            }
        }
        match super::embed_schema_data(&Fails) {
            Err(super::SchemaRenderError::Json(error)) => {
                assert!(error.to_string().contains("schema serialization failed"))
            }
            _ => panic!("serialization failure did not reach caller"),
        }
    }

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
            report: crate::diff::diff_schema(&old, &new, hostile, &label).unwrap(),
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
