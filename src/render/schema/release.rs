use super::{
    describe_change, esc, logical_change_table, page, slug, HistoryEntry, SchemaPage,
    SchemaPageKind, TableKey,
};
use crate::schema_snapshot::SchemaSet;
use std::collections::BTreeMap;
use std::fmt::Write;

pub(super) fn render_history_pages(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    history: &[HistoryEntry],
    links: &BTreeMap<String, BTreeMap<String, String>>,
    removed_links: &BTreeMap<TableKey, String>,
    data: &str,
) -> Vec<SchemaPage> {
    let index = render_history_index(history);
    let mut pages = vec![SchemaPage {
        path: "changes/index.html".into(),
        html: page("Schema changes", &index, data),
        kind: SchemaPageKind::ChangesIndex,
    }];
    for (number, entry) in history.iter().enumerate() {
        pages.push(render_release(
            set,
            versions,
            number,
            entry,
            links,
            removed_links,
            data,
        ));
    }
    pages
}

fn render_history_index(history: &[HistoryEntry]) -> String {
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
    index
}

fn render_release(
    set: &SchemaSet,
    versions: &[(String, SchemaSet)],
    number: usize,
    entry: &HistoryEntry,
    links: &BTreeMap<String, BTreeMap<String, String>>,
    removed_links: &BTreeMap<TableKey, String>,
    data: &str,
) -> SchemaPage {
    use crate::diff::report::Compatibility;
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
                .or_else(|| {
                    versions
                        .get(number + 1)
                        .and_then(|v| logical_change_table(&v.1, path))
                })
                .or_else(|| {
                    versions
                        .get(number)
                        .and_then(|v| logical_change_table(&v.1, path))
                });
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
    SchemaPage {
        path: format!("changes/{}.html", slug(&entry.label)).into(),
        html: page(&format!("Changes in {}", entry.label), &body, data),
        kind: SchemaPageKind::Changes,
    }
}
