use super::{esc, table_key};
use crate::schema_snapshot::DatabaseSchema;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A deterministic, self-contained FK diagram. Cyclic nodes share a depth.
pub(super) fn relationship_diagram(
    db: &DatabaseSchema,
    links: &BTreeMap<String, String>,
    label: &str,
) -> String {
    let edges = relationship_edges(db, links);
    if edges.is_empty() {
        return String::new();
    }
    let nodes: Vec<_> = edges
        .iter()
        .flat_map(|(a, b)| [a.clone(), b.clone()])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let depth = component_depths(&nodes, &edges);
    render_diagram(nodes, edges, depth, links, label)
}

fn relationship_edges(
    db: &DatabaseSchema,
    links: &BTreeMap<String, String>,
) -> BTreeSet<(String, String)> {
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
    edges
}

fn component_depths(nodes: &[String], edges: &BTreeSet<(String, String)>) -> Vec<usize> {
    let n = nodes.len();
    let mut outgoing = vec![BTreeSet::<usize>::new(); n];
    let mut incoming = vec![BTreeSet::<usize>::new(); n];
    for (a, b) in edges {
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
    depth
}

fn render_diagram(
    nodes: Vec<String>,
    edges: BTreeSet<(String, String)>,
    depth: Vec<usize>,
    links: &BTreeMap<String, String>,
    label: &str,
) -> String {
    let mut rows = BTreeMap::<usize, usize>::new();
    let mut pos = BTreeMap::new();
    for (i, node) in nodes.iter().enumerate() {
        let row = rows.entry(depth[i]).or_default();
        pos.insert(node.clone(), (20 + depth[i] * 230, 20 + *row * 74));
        *row += 1;
    }
    let width = depth.iter().max().copied().unwrap_or(0) * 230 + 260;
    let height = rows.values().max().copied().unwrap_or(0) * 74 + 20;
    let mut out=format!("<section class=\"relationship-diagram\"><h2>{}</h2><svg viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"Table relationship diagram\" style=\"width:100%;max-width:{width}px;height:auto\"><defs><marker id=\"schema-arrow\" viewBox=\"0 0 8 8\" refX=\"7\" refY=\"4\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto\"><path d=\"M0,0 L8,4 L0,8 z\" fill=\"var(--accent)\"/></marker></defs>", esc(label));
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
