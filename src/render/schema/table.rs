use super::{esc, render_badges, table_for, table_key, value_text, EventKind, HistoryBadges};
use crate::schema_snapshot::{DatabaseSchema, EngineSnapshot, TblsTable};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

pub(super) fn render_table(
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
    render_columns(body, table, db, engine, badges);
    render_removed_columns(body, table, db, engine, badges);
    render_definitions(body, table, engine);
    render_relations(body, table, db, engine, links);
    render_ddl(body, table);
}

fn render_columns(
    body: &mut String,
    table: &TblsTable,
    db: &DatabaseSchema,
    engine: &EngineSnapshot,
    badges: &HistoryBadges,
) {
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
            write!(body, "<tr class=\"searchable\"><td><code>{}</code>{badge}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>", esc(&column.name), esc(&column.kind), match column.nullable { Some(true) => "nullable", Some(false) => "not null", None => "unknown" }, value_text(column.default.as_ref()), markers.into_iter().map(|m| format!("<span class=\"key\">{m}</span>")).collect::<Vec<_>>().join(" "), column.comment.as_deref().filter(|s| !s.trim().is_empty()).map(esc).unwrap_or_else(|| format!("<span class=\"note\">No comment recorded for column {}.</span>",esc(&column.name)))).unwrap();
        }
        body.push_str("</tbody></table>");
    }
}
fn render_removed_columns(
    body: &mut String,
    table: &TblsTable,
    db: &DatabaseSchema,
    engine: &EngineSnapshot,
    badges: &HistoryBadges,
) {
    let logical_table = table_key(db, engine, &table.name);
    let removed_columns: Vec<_> = badges
        .columns
        .iter()
        .filter(|((database, table_name, engine_name, column), events)| {
            database == db.name.as_str()
                && table_name == logical_table
                && engine_name == engine.engine.as_str()
                && !table.columns.iter().any(|c| c.name == *column)
                && events.iter().any(|(kind, _)| *kind == EventKind::Removed)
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
}
fn render_definitions(body: &mut String, table: &TblsTable, engine: &EngineSnapshot) {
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
                        i.comment
                            .as_deref()
                            .filter(|c| !c.trim().is_empty())
                            .map(|c| format!(" — comment: {c}"))
                            .unwrap_or_default()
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
                        t.comment
                            .as_deref()
                            .filter(|c| !c.trim().is_empty())
                            .map(|c| format!(" — comment: {c}"))
                            .unwrap_or_default()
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
}
fn render_relations(
    body: &mut String,
    table: &TblsTable,
    db: &DatabaseSchema,
    engine: &EngineSnapshot,
    links: &BTreeMap<String, String>,
) {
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
}
fn render_ddl(body: &mut String, table: &TblsTable) {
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

/// Render the shared engine tab strip and panels for current and removed tables.
pub(super) fn render_engine_tabs(
    body: &mut String,
    db: &DatabaseSchema,
    name: &str,
    links: &BTreeMap<String, String>,
    badges: &HistoryBadges,
    show_missing: bool,
) {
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
            render_table(body, table, db, engine, links, badges);
            body.push_str("</section>");
        } else if show_missing {
            write!(
                body,
                "<p>not present in {}</p>",
                esc(engine.engine.as_str())
            )
            .unwrap();
        }
    }
    body.push_str("</div>");
}
