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

const SCHEMA_STYLE: &str = r#"table{width:100%;table-layout:fixed;border-collapse:collapse}th,td{text-align:left;vertical-align:top;padding:.4rem;border-bottom:1px solid var(--border);overflow-wrap:anywhere;word-break:break-word}code,pre,summary,h1,h2,h3,p,a{overflow-wrap:anywhere;word-break:break-word}pre{white-space:pre-wrap}button{padding:.4rem;margin:.2rem;border:1px solid var(--border);border-radius:.25rem;background:var(--bg);color:var(--fg)}button[aria-selected=true]{background:var(--accent);color:var(--bg)}[hidden]{display:none!important}.engine-panel{border-bottom:1px solid var(--border)}.schema-search{max-width:100%}details{margin:1rem 0}section{min-width:0}.stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(9rem,1fr));gap:.75rem}.stats b{display:block;font-size:1.4rem}.pill,.key{display:inline-block;border:1px solid var(--border);border-radius:.4rem;padding:0 .3rem;font-size:.78rem}.key{font-weight:700;margin-right:.25rem}.note,.rule{color:var(--muted);font-size:.85rem}.timeline{padding-left:1.25rem}.dot{margin-left:.2rem}.dot.breaking{color:#b42318}.dot.review{color:#8a5a00}.dot.compatible{color:#1d6b3a}.relationship-diagram svg{max-width:100%}.schema-overview th:first-child{width:28%}.schema-overview th:nth-child(2){width:24%}.schema-overview th:nth-child(3){width:10%}.schema-overview th:nth-child(4){width:23%}.schema-overview th:nth-child(5){width:15%}"#;
const SCRIPT: &str = r#"(()=>{const input=document.getElementById('schema-search');if(input)input.addEventListener('input',()=>{const q=input.value.toLowerCase();for(const row of document.querySelectorAll('[data-search]'))row.hidden=!row.dataset.search.includes(q)});for(const group of document.querySelectorAll('[data-tabs]')){const panels=[...group.querySelectorAll('[data-panel]')];const buttons=[...group.querySelectorAll('[data-tab]')];function select(id){for(const p of panels)p.hidden=p.dataset.panel!==id;for(const b of buttons)b.setAttribute('aria-selected',String(b.dataset.tab===id))}for(const b of buttons)b.addEventListener('click',()=>select(b.dataset.tab));if(buttons.length)select(buttons[0].dataset.tab)}})();"#;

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
    let current_tables = table_presence(set);
    let mut removed_links = BTreeMap::new();
    let mut removed_used = BTreeMap::<String, BTreeSet<String>>::new();
    for (key, events) in &badges.tables {
        if !current_tables.contains(key) && events.iter().any(|(kind, _)| *kind == "removed") {
            let used = removed_used.entry(slug(&key.0)).or_default();
            let target = format!(
                "removed/{}/{}.html",
                slug(&key.0),
                reference_name(&key.1, "t", used)
            );
            removed_links.insert(key.clone(), target);
        }
    }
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
        index.push_str(&relationship_diagram(db, &links[db.name.as_str()]));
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
    let mut pages = vec![SchemaPage { path: "index.html".into(), html: page("Database schemas", &format!("<label>Search tables, columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label>{index}"), &data), kind: "schema-index" }];
    for db in &set.databases {
        for name in table_names(db) {
            let mut body = format!("<p><a href=\"../index.html\">All schemas</a></p><h2>{}</h2><label>Search columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label><div data-tabs><div role=\"tablist\">", esc(&name));
            if let Some(events) = badges
                .tables
                .get(&(db.name.as_str().to_owned(), name.clone()))
            {
                let at = body.find("<div data-tabs>").expect("tab container");
                let badge = render_badges(events, "../changes/");
                let last_added = events.iter().rposition(|(kind, _)| *kind == "added");
                let lifecycle = last_added
                    .map(|i| {
                        let recreated = events[..i].iter().any(|(kind, _)| *kind == "removed");
                        format!(
                            " <span class=\"pill\">{} {}</span>",
                            if recreated { "re-created in" } else { "since" },
                            esc(&events[i].1)
                        )
                    })
                    .unwrap_or_default();
                body.insert_str(at, &format!("{lifecycle}{badge}"));
            } else if let Some((label, _)) = versions.first() {
                let at = body.find("<div data-tabs>").expect("tab container");
                body.insert_str(
                    at,
                    &format!(
                        " <span class=\"pill\">since {} or earlier</span>",
                        esc(label)
                    ),
                );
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
            body.push_str(&table_timeline(
                db.name.as_str(),
                &name,
                versions,
                history,
                "../changes/",
            ));
            pages.push(SchemaPage {
                path: links[db.name.as_str()][&name].clone().into(),
                html: page(&name, &body, &data),
                kind: "schema-table",
            });
        }
    }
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
    for ((database, name), target) in &removed_links {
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
            let mut body = format!("<p><a href=\"../../index.html\">All schemas</a></p><h2>{}</h2><p>Removed; last present in {}</p><div data-tabs><div role=\"tablist\">", esc(name), esc(label));
            for (idx, engine) in db.engines.iter().enumerate() {
                if table_for(db, engine, name).is_some() {
                    write!(body, "<button type=\"button\" role=\"tab\" data-tab=\"e{idx}\" aria-selected=\"false\">{}</button>", esc(engine.engine.as_str())).unwrap();
                }
            }
            body.push_str("</div>");
            for (idx, engine) in db.engines.iter().enumerate() {
                if let Some(table) = table_for(db, engine, name) {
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
                        &BTreeMap::new(),
                        &HistoryBadges::default(),
                    );
                    body.push_str("</section>");
                }
            }
            body.push_str("</div>");
            body.push_str(&table_timeline(
                database,
                name,
                versions,
                history,
                "../../changes/",
            ));
            pages.push(SchemaPage {
                path: target.into(),
                html: page(name, &body, &data),
                kind: "schema-removed-table",
            });
        }
    }
    for item in &mut pages {
        let current = item.path.to_string_lossy().replace('\\', "/");
        let prefix = "../".repeat(item.path.components().count().saturating_sub(1));
        let nav = schema_navigation(set, history, &links, &removed_links, &current, &prefix);
        let content = item.html.replace("<label>Search tables, columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label>", "")
            .replace("<label>Search columns and comments <input id=\"schema-search\" class=\"schema-search\" type=\"search\"></label>", "");
        let search = "<label class=\"search\">Search <input id=\"schema-search\" type=\"search\" autocomplete=\"off\" placeholder=\"tables and columns\"></label>";
        item.html = crate::render::reference_style::shell(
            &content,
            style,
            SCHEMA_STYLE,
            &nav,
            &root_page
                .map(|page| format!("{prefix}../{page}"))
                .unwrap_or_else(|| format!("{prefix}index.html")),
            search,
        );
    }
    let counts = SchemaCounts {
        databases: set.databases.len(),
        tables: links.values().map(BTreeMap::len).sum(),
        engines: set.databases.iter().map(|db| db.engines.len()).sum(),
    };
    Ok((pages, counts))
}

/// A deterministic, self-contained FK diagram. Cyclic nodes share a depth.
fn relationship_diagram(db: &DatabaseSchema, links: &BTreeMap<String, String>) -> String {
    let mut edges = BTreeSet::new();
    for engine in &db.engines {
        for relation in &engine.tbls.relations {
            if let Some(parent) = &relation.parent_table {
                let from = table_key(db, engine, parent).to_owned();
                let to = table_key(db, engine, &relation.table).to_owned();
                if links.contains_key(&from) && links.contains_key(&to) {
                    edges.insert((from, to));
                }
            }
        }
    }
    if edges.is_empty() {
        return String::new();
    }
    let nodes: Vec<_> = edges
        .iter()
        .flat_map(|(a, b)| [a.clone(), b.clone()])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let n = nodes.len();
    let mut outgoing = vec![BTreeSet::<usize>::new(); n];
    let mut incoming = vec![BTreeSet::<usize>::new(); n];
    for (a, b) in &edges {
        let from = nodes.binary_search(a).unwrap();
        let to = nodes.binary_search(b).unwrap();
        outgoing[from].insert(to);
        incoming[to].insert(from);
    }
    // Collapse strongly connected components so cycles occupy one FK depth.
    let mut seen = vec![false; n];
    let mut order = Vec::with_capacity(n);
    for start in 0..n {
        if seen[start] {
            continue;
        }
        let mut stack = vec![(start, false)];
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                order.push(node);
                continue;
            }
            if seen[node] {
                continue;
            }
            seen[node] = true;
            stack.push((node, true));
            for &next in outgoing[node].iter().rev() {
                if !seen[next] {
                    stack.push((next, false));
                }
            }
        }
    }
    let mut component = vec![usize::MAX; n];
    let mut component_count = 0;
    for &start in order.iter().rev() {
        if component[start] != usize::MAX {
            continue;
        }
        let mut stack = vec![start];
        component[start] = component_count;
        while let Some(node) = stack.pop() {
            for &next in &incoming[node] {
                if component[next] == usize::MAX {
                    component[next] = component_count;
                    stack.push(next);
                }
            }
        }
        component_count += 1;
    }
    let mut graph = vec![BTreeSet::<usize>::new(); component_count];
    let mut indegree = vec![0usize; component_count];
    for (from, targets) in outgoing.iter().enumerate() {
        for &to in targets {
            let (a, b) = (component[from], component[to]);
            if a != b && graph[a].insert(b) {
                indegree[b] += 1;
            }
        }
    }
    let mut ready: BTreeSet<usize> = indegree
        .iter()
        .enumerate()
        .filter_map(|(i, count)| (*count == 0).then_some(i))
        .collect();
    let mut component_depth = vec![0usize; component_count];
    while let Some(node) = ready.pop_first() {
        for &next in &graph[node] {
            component_depth[next] = component_depth[next].max(component_depth[node] + 1);
            indegree[next] -= 1;
            if indegree[next] == 0 {
                ready.insert(next);
            }
        }
    }
    let depth: Vec<_> = component.iter().map(|i| component_depth[*i]).collect();
    let mut rows = BTreeMap::<usize, usize>::new();
    let mut pos = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let row = rows.entry(depth[i]).or_default();
        pos.insert(node.clone(), (20 + depth[i] * 230, 20 + *row * 74));
        *row += 1;
    }
    let width = depth.iter().max().copied().unwrap_or(0) * 230 + 260;
    let height = rows.values().max().copied().unwrap_or(0) * 74 + 20;
    let mut out=format!("<section class=\"relationship-diagram\"><h2>Relationships</h2><svg viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"Table relationship diagram\" style=\"width:100%;max-width:{width}px;height:auto\"><defs><marker id=\"schema-arrow\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0 L8,4 L0,8 z\" fill=\"var(--accent)\"/></marker></defs>");
    for (a, b) in edges {
        let (ax, ay) = pos[&a];
        let (bx, by) = pos[&b];
        if a == b {
            write!(out,"<path d=\"M {} {} c 40 -28 40 38 0 10\" fill=\"none\" stroke=\"var(--accent)\" marker-end=\"url(#schema-arrow)\"/>",ax+200,ay+12).unwrap();
        } else if ax == bx {
            write!(out,"<path d=\"M {} {} C {} {}, {} {}, {} {}\" fill=\"none\" stroke=\"var(--accent)\" marker-end=\"url(#schema-arrow)\"/>",ax+200,ay+20,ax+245,ay+20,bx+245,by+20,bx+200,by+20).unwrap();
        } else {
            write!(out,"<path d=\"M {} {} L {} {}\" fill=\"none\" stroke=\"var(--accent)\" marker-end=\"url(#schema-arrow)\"/>",ax+200,ay+20,bx,by+20).unwrap();
        }
    }
    for name in nodes {
        let (x, y) = pos[&name];
        let sizing = if name.chars().count() > 24 {
            " textLength=\"180\" lengthAdjust=\"spacingAndGlyphs\""
        } else {
            ""
        };
        write!(out,"<a href=\"{}\"><rect x=\"{x}\" y=\"{y}\" width=\"200\" height=\"40\" rx=\"6\" fill=\"var(--bg)\" stroke=\"var(--border)\"/><text x=\"{}\" y=\"{}\" fill=\"var(--fg)\"{sizing}>{}</text></a>",esc(&links[&name]),x+10,y+25,esc(&name)).unwrap();
    }
    out.push_str("</svg></section>");
    out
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
            "<a href=\"{}{}\"{} data-search=\"{}\"><span>{}</span>{}</a>",
            esc(prefix),
            esc(target),
            active,
            esc(&label.to_lowercase()),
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
    nav.push_str("<h2>Releases</h2>");
    if !history.is_empty() {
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
    nav.push_str("<h2>Removed tables</h2>");
    if !removed_links.is_empty() {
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
    if let Some(comment) = table.comment.as_deref().filter(|s| !s.trim().is_empty()) {
        write!(body, "<p class=\"description\">{}</p>", esc(comment)).unwrap();
    } else {
        write!(
            body,
            "<p class=\"note\">No comment recorded for table {}.</p>",
            esc(&table.name)
        )
        .unwrap();
    }
    if !table.columns.is_empty() {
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
                    if kind.contains("UNIQUE") && c.columns.len() == 1 {
                        markers.insert("UQ");
                    }
                }
            }
            for i in &table.indexes {
                if i.columns.len() == 1
                    && i.columns.contains(&column.name)
                    && i.def
                        .as_deref()
                        .is_some_and(|d| d.to_ascii_uppercase().contains("UNIQUE"))
                {
                    markers.insert("UQ");
                }
            }
            for r in &engine.tbls.relations {
                if r.table == table.name && r.columns.contains(&column.name) {
                    markers.insert("FK");
                }
            }
            if markers.contains("PK") {
                markers.remove("UQ");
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
            write!(body, "<tr data-search=\"{}\"><td><code>{}</code>{badge}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&format!("{} {}", column.name, column.comment.as_deref().unwrap_or("")).to_lowercase()), esc(&column.name), esc(&column.kind), match column.nullable { Some(true) => "nullable", Some(false) => "not null", None => "unknown" }, value_text(column.default.as_ref()), markers.into_iter().map(|m| format!("<span class=\"key\">{m}</span>")).collect::<Vec<_>>().join(" "), column.comment.as_deref().filter(|s| !s.trim().is_empty()).map(esc).unwrap_or_else(|| format!("<span class=\"note\">No comment recorded for column {}.</span>",esc(&column.name)))).unwrap();
        }
        body.push_str("</tbody></table>");
    }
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
                .filter(|i| {
                    !(engine.engine.as_str().eq_ignore_ascii_case("sqlite")
                        && i.name.starts_with("sqlite_autoindex"))
                })
                .map(|i| {
                    format!(
                        "{}: {} — columns: {} {}",
                        i.name,
                        i.def
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!(
                                "No definition recorded for index {}",
                                i.name
                            )),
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
                .filter(|c| {
                    !(engine.engine.as_str().eq_ignore_ascii_case("sqlite")
                        && c.name.starts_with("sqlite_autoindex"))
                })
                .map(|c| {
                    let name = if c.name.is_empty() || c.name == "-" {
                        ""
                    } else {
                        c.name.as_str()
                    };
                    let definition = c
                        .def
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(str::to_owned)
                        .unwrap_or_else(|| {
                            format!("No definition text recorded for {} constraint", c.kind)
                        });
                    let named = if name.is_empty() {
                        String::new()
                    } else {
                        format!(" {name}")
                    };
                    let columns = if c.columns.is_empty() {
                        String::new()
                    } else {
                        format!(" — columns: {}", c.columns.join(", "))
                    };
                    let references = c
                        .referenced_table
                        .as_deref()
                        .map(|table| {
                            format!(
                                " — references: {table} ({})",
                                c.referenced_columns.join(", ")
                            )
                        })
                        .unwrap_or_default();
                    format!("{}{named}: {definition}{columns}{references}", c.kind)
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
                        t.def
                            .as_deref()
                            .filter(|s| !s.trim().is_empty())
                            .map(str::to_owned)
                            .unwrap_or_else(|| format!(
                                "No definition recorded for trigger {}",
                                t.name
                            )),
                        t.comment.as_deref().unwrap_or("")
                    )
                })
                .collect(),
        ),
    ] {
        if entries.is_empty() {
            continue;
        }
        write!(body, "<h3>{label}</h3><ul>").unwrap();
        for entry in entries {
            write!(body, "<li>{}</li>", esc(&entry)).unwrap();
        }
        body.push_str("</ul>");
    }
    for (heading, incoming) in [("References", false), ("Referenced by", true)] {
        let relations: Vec<_> = engine
            .tbls
            .relations
            .iter()
            .filter(|relation| {
                if incoming {
                    relation.parent_table.as_deref() == Some(table.name.as_str())
                } else {
                    relation.table == table.name
                }
            })
            .collect();
        if relations.is_empty() {
            continue;
        }
        write!(body, "<h3>{heading}</h3><ul>").unwrap();
        for relation in relations {
            let other = if incoming {
                relation.table.as_str()
            } else {
                relation.parent_table.as_deref().unwrap_or("")
            };
            let direction = if incoming { "incoming" } else { "outgoing" };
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
        body.push_str("</ul>");
    }
    if let Some(ddl) = table.def.as_deref().filter(|s| !s.trim().is_empty()) {
        write!(
            body,
            "<details><summary>DDL</summary><pre>{}</pre></details>",
            esc(ddl)
        )
        .unwrap();
    } else {
        write!(
            body,
            "<p class=\"note\">No DDL recorded for table {}.</p>",
            esc(&table.name)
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
                logical_change_table(&versions[number + 1].1, path)
                    .or_else(|| logical_change_table(&versions[number].1, path))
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

fn render_history_pages(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    links: &BTreeMap<String, BTreeMap<String, String>>,
    removed_links: &BTreeMap<TableKey, String>,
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
        for (heading, compatibility) in [
            ("Breaking", Compatibility::Breaking),
            ("Needs review", Compatibility::Unknown),
            ("Compatible", Compatibility::Compatible),
        ] {
            let mut groups = BTreeMap::<Option<TableKey>, Vec<&crate::diff::report::Change>>::new();
            for change in entry
                .report
                .changes
                .iter()
                .filter(|c| c.compatibility() == compatibility)
            {
                let path = change.path();
                let key = logical_change_table(set, path)
                    .or_else(|| logical_change_table(&versions[number + 1].1, path))
                    .or_else(|| logical_change_table(&versions[number].1, path));
                groups.entry(key).or_default().push(change);
            }
            if groups.is_empty() {
                continue;
            }
            write!(body, "<section><h2>{heading}</h2>").unwrap();
            for (key, changes) in groups {
                if let Some((db, table)) = &key {
                    let target = links
                        .get(db)
                        .and_then(|files| files.get(table))
                        .or_else(|| removed_links.get(&(db.clone(), table.clone())));
                    if let Some(target) = target {
                        write!(
                            body,
                            "<h3><a href=\"../{}\">{}.{}</a></h3>",
                            esc(target),
                            esc(db),
                            esc(table)
                        )
                        .unwrap();
                    } else {
                        write!(body, "<h3>{}.{}</h3>", esc(db), esc(table)).unwrap();
                    }
                } else {
                    body.push_str("<h3>Database and engine changes</h3>");
                }
                body.push_str("<ul>");
                for change in changes {
                    write!(body, "<li>{}</li>", describe_change(change)).unwrap();
                }
                body.push_str("</ul>");
            }
            body.push_str("</section>");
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
