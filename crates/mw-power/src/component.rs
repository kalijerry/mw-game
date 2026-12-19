//! Connected components over usable links, flat CSR adjacency, and iterative HLD.

use crate::topology::Topology;
use crate::types::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Supply {
    Source(usize),
    Store(usize),
}

/// Precomputed per-component view of a grid topology for fast routing and caching.
#[derive(Clone, Debug, Default)]
pub(crate) struct ComponentGraph {
    pub(crate) comp_of: Vec<usize>,
    pub(crate) comp_count: usize,
    pub(crate) local_node: Vec<usize>,
    pub(crate) comp_node_offset: Vec<usize>,
    pub(crate) comp_node_count: Vec<usize>,
    pub(crate) csr_head: Vec<usize>,
    pub(crate) csr_to: Vec<usize>,
    pub(crate) csr_edge: Vec<usize>,
    pub(crate) csr_dir: Vec<i8>,
    pub(crate) links_flat: Vec<usize>,
    pub(crate) comp_links: Vec<(usize, usize)>,
    pub(crate) sources_flat: Vec<usize>,
    pub(crate) comp_sources: Vec<(usize, usize)>,
    pub(crate) stores_flat: Vec<usize>,
    pub(crate) comp_stores: Vec<(usize, usize)>,
    pub(crate) supplies_flat: Vec<Supply>,
    pub(crate) comp_supplies: Vec<(usize, usize)>,
    pub(crate) is_tree: Vec<bool>,
    pub(crate) tree_offset: Vec<usize>,
    pub(crate) tree_len: Vec<usize>,
    pub(crate) parent_node: Vec<usize>,
    pub(crate) parent_edge: Vec<usize>,
    pub(crate) depth: Vec<u32>,
    pub(crate) head: Vec<usize>,
    pub(crate) pos: Vec<usize>,
    pub(crate) edge_at_pos: Vec<usize>,
}

fn find(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

impl ComponentGraph {
    pub(crate) fn build(spec: &GridSpec, topo: &Topology) -> Self {
        let n = spec.nodes;
        let mut parent: Vec<usize> = (0..n).collect();
        let mut usable = Vec::new();
        for (i, link) in spec.links.iter().enumerate() {
            if link.a < n && link.b < n && link.a != link.b && topo.link_usable(link) {
                usable.push(i);
                let (ra, rb) = (find(&mut parent, link.a), find(&mut parent, link.b));
                if ra != rb {
                    parent[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let mut root_comp = vec![usize::MAX; n];
        let (mut comp_of, mut local_node) = (vec![0; n], vec![0; n]);
        let mut comp_node_count = Vec::new();
        for node in 0..n {
            let r = find(&mut parent, node);
            let c = if root_comp[r] == usize::MAX {
                let id = comp_node_count.len();
                root_comp[r] = id;
                comp_node_count.push(0);
                id
            } else {
                root_comp[r]
            };
            comp_of[node] = c;
            local_node[node] = comp_node_count[c];
            comp_node_count[c] += 1;
        }
        let comp_count = comp_node_count.len();
        let comp_node_offset = prefix_offsets(&comp_node_count);

        let mut comp_edge_count = vec![0usize; comp_count];
        let mut deg = vec![0usize; n];
        for &e in &usable {
            let l = &spec.links[e];
            let c = comp_of[l.a];
            comp_edge_count[c] += 1;
            deg[comp_node_offset[c] + local_node[l.a]] += 1;
            deg[comp_node_offset[c] + local_node[l.b]] += 1;
        }
        let (comp_links, link_acc) = span_table(&comp_edge_count);
        let mut csr_head = Vec::with_capacity(n + 1);
        csr_head.push(0);
        let mut edge_acc = 0;
        for &d in &deg {
            edge_acc += d;
            csr_head.push(edge_acc);
        }
        let mut cursor = csr_head[..n].to_vec();
        let (mut csr_to, mut csr_edge) = (vec![0; edge_acc], vec![0; edge_acc]);
        let mut csr_dir = vec![0i8; edge_acc];
        let mut links_flat = vec![0; link_acc];
        let mut cur_e = vec![0usize; comp_count];
        for &e in &usable {
            let l = &spec.links[e];
            let c = comp_of[l.a];
            let le = cur_e[c];
            cur_e[c] += 1;
            links_flat[comp_links[c].0 + le] = e;
            let (la, lb) = (local_node[l.a], local_node[l.b]);
            for (u, v, d) in [(la, lb, 1i8), (lb, la, -1i8)] {
                let g = comp_node_offset[c] + u;
                let p = cursor[g];
                csr_to[p] = v;
                csr_edge[p] = le;
                csr_dir[p] = d;
                cursor[g] = p + 1;
            }
        }
        let (sources_flat, comp_sources, stores_flat, comp_stores, supplies_flat, comp_supplies) =
            partition_terminals(spec, topo, &comp_of, comp_count);
        let is_tree = (0..comp_count)
            .map(|c| comp_edge_count[c] + 1 == comp_node_count[c])
            .collect();
        let mut g = Self {
            comp_of,
            comp_count,
            local_node,
            comp_node_offset,
            comp_node_count,
            csr_head,
            csr_to,
            csr_edge,
            csr_dir,
            links_flat,
            comp_links,
            sources_flat,
            comp_sources,
            stores_flat,
            comp_stores,
            supplies_flat,
            comp_supplies,
            is_tree,
            tree_offset: vec![usize::MAX; comp_count],
            tree_len: vec![0; comp_count],
            ..Self::default()
        };
        g.build_hld();
        g
    }

    pub(crate) fn neighbors(&self, comp: usize, local: usize) -> std::ops::Range<usize> {
        let g = self.comp_node_offset[comp] + local;
        self.csr_head[g]..self.csr_head[g + 1]
    }
}

fn prefix_offsets(counts: &[usize]) -> Vec<usize> {
    let mut acc = 0;
    counts
        .iter()
        .map(|&c| {
            let o = acc;
            acc += c;
            o
        })
        .collect()
}

fn span_table(counts: &[usize]) -> (Vec<(usize, usize)>, usize) {
    let mut acc = 0;
    let out = counts
        .iter()
        .map(|&c| {
            let o = acc;
            acc += c;
            (o, c)
        })
        .collect();
    (out, acc)
}

fn flatten<T>(groups: Vec<Vec<T>>) -> (Vec<T>, Vec<(usize, usize)>) {
    let mut spans = Vec::with_capacity(groups.len());
    let mut flat = Vec::new();
    for g in groups {
        let st = flat.len();
        flat.extend(g);
        spans.push((st, flat.len() - st));
    }
    (flat, spans)
}

type TerminalSlices = (
    Vec<usize>,
    Vec<(usize, usize)>,
    Vec<usize>,
    Vec<(usize, usize)>,
    Vec<Supply>,
    Vec<(usize, usize)>,
);

fn partition_terminals(
    spec: &GridSpec,
    topo: &Topology,
    comp_of: &[usize],
    comp_count: usize,
) -> TerminalSlices {
    let mut by_src: Vec<Vec<(u8, usize)>> = vec![Vec::new(); comp_count];
    let mut by_store: Vec<Vec<usize>> = vec![Vec::new(); comp_count];
    let mut by_sup: Vec<Vec<(u8, usize, Supply)>> = vec![Vec::new(); comp_count];
    for (i, s) in spec.sources.iter().enumerate() {
        if topo.source_status[i] == TermStatus::Ok && s.port.node < spec.nodes {
            let c = comp_of[s.port.node];
            by_src[c].push((s.priority, i));
            by_sup[c].push((s.priority, i, Supply::Source(i)));
        }
    }
    let off = spec.sources.len();
    for (i, s) in spec.stores.iter().enumerate() {
        if topo.store_status[i] == TermStatus::Ok && s.port.node < spec.nodes {
            let c = comp_of[s.port.node];
            by_store[c].push(i);
            by_sup[c].push((s.priority, i + off, Supply::Store(i)));
        }
    }
    for v in &mut by_src {
        v.sort_by_key(|&(p, i)| (p, i));
    }
    for v in &mut by_sup {
        v.sort_by_key(|&(p, o, _)| (p, o));
    }
    let (sources_flat, comp_sources) = flatten(
        by_src
            .into_iter()
            .map(|v| v.into_iter().map(|(_, i)| i).collect())
            .collect(),
    );
    let (stores_flat, comp_stores) = flatten(by_store);
    let (supplies_flat, comp_supplies) = flatten(
        by_sup
            .into_iter()
            .map(|v| v.into_iter().map(|(_, _, s)| s).collect())
            .collect(),
    );
    (
        sources_flat,
        comp_sources,
        stores_flat,
        comp_stores,
        supplies_flat,
        comp_supplies,
    )
}
