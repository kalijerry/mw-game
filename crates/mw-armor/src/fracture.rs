//! 结构环断开时的确定性连通分量拆分。
//!
//! 先执行局部环路快检：若全部已断接缝所在条带对仍存在未断开平行接缝，则直接判定无脱离碎片。
//! 否则回退到压缩条带图上的确定性 BFS（按 [`StripId`] 与字典序排序），输出受
//! [`ArmorBudgetConfig::max_fragment_bodies`] 约束的碎片清单。
//! 当前 [`ArmorState`] 仅通过断缝表达结构断开，条带内部恒连通，因此压缩条带图是精确解。
use crate::config::ArmorBudgetConfig;
use crate::state::ArmorState;
use crate::topology::ArmorTopology;
use crate::types::{LocalCell, StripId};
use std::collections::{BTreeSet, VecDeque};

/// 检测脱离主载具组件的独立碎片格集合。
///
/// 返回的每个碎片内格坐标按字典序升序排列，碎片之间按首格坐标升序排列；
/// 若 `root_cell` 不在拓扑内、无断缝或 `budget.max_fragment_bodies == 0`，返回空列表。
#[must_use]
pub fn find_detached_fragments(
    root_cell: LocalCell,
    topology: &ArmorTopology,
    state: &ArmorState,
    budget: &ArmorBudgetConfig,
) -> Vec<Vec<LocalCell>> {
    if state.severed_seam_count() == 0 || budget.max_fragment_bodies == 0 {
        return Vec::new();
    }
    let Some(root_strip) = topology.strip_at(root_cell) else {
        return Vec::new();
    };
    if all_severed_pairs_still_bridged(topology, state) {
        return Vec::new();
    }

    let strip_count = topology.strips().len();
    let adj = build_strip_adjacency(topology, state, strip_count);
    let mut visited = vec![false; strip_count];
    bfs_mark(root_strip, &adj, &mut visited);

    let mut fragments = Vec::new();
    for idx in 0..strip_count {
        if visited[idx] {
            continue;
        }
        let comp_strips = bfs_collect(StripId(idx as u32), &adj, &mut visited);
        let mut cells = Vec::new();
        for sid in comp_strips {
            if let Some(strip) = topology.strip(sid) {
                cells.extend_from_slice(&strip.cells);
            }
        }
        if !cells.is_empty() {
            cells.sort();
            fragments.push(cells);
        }
    }

    fragments.sort_by_key(|cells| cells[0]);
    fragments.truncate(budget.max_fragment_bodies);
    fragments
}

/// 局部环路快检：确认每一对曾断缝的平行条带之间是否仍保留至少一条未断开接缝。
fn all_severed_pairs_still_bridged(topology: &ArmorTopology, state: &ArmorState) -> bool {
    let mut broken_pairs: BTreeSet<(StripId, StripId)> = BTreeSet::new();
    for &seam_id in state.severed_seams() {
        if let Some(edge) = topology.seam(seam_id) {
            broken_pairs.insert((edge.strip_a, edge.strip_b));
        }
    }
    if broken_pairs.is_empty() {
        return true;
    }
    for edge in topology.seams() {
        if !state.is_seam_severed(edge.id) {
            broken_pairs.remove(&(edge.strip_a, edge.strip_b));
            if broken_pairs.is_empty() {
                return true;
            }
        }
    }
    false
}

/// 构建当前未断开接缝与全部正交/相交锚点构成的规范序条带邻接表。
fn build_strip_adjacency(
    topology: &ArmorTopology,
    state: &ArmorState,
    strip_count: usize,
) -> Vec<Vec<StripId>> {
    let mut adj = vec![Vec::new(); strip_count];
    for edge in topology.seams() {
        if state.is_seam_severed(edge.id) {
            continue;
        }
        push_undirected(&mut adj, edge.strip_a, edge.strip_b);
    }
    for anchor in topology.anchors() {
        push_undirected(&mut adj, anchor.strip_a, anchor.strip_b);
    }
    for neighbors in &mut adj {
        neighbors.sort();
        neighbors.dedup();
    }
    adj
}

fn push_undirected(adj: &mut [Vec<StripId>], a: StripId, b: StripId) {
    let ia = a.0 as usize;
    let ib = b.0 as usize;
    if ia == ib || ia >= adj.len() || ib >= adj.len() {
        return;
    }
    adj[ia].push(b);
    adj[ib].push(a);
}

fn bfs_mark(start: StripId, adj: &[Vec<StripId>], visited: &mut [bool]) {
    let mut queue = VecDeque::new();
    visited[start.0 as usize] = true;
    queue.push_back(start);
    while let Some(curr) = queue.pop_front() {
        for &nb in &adj[curr.0 as usize] {
            let idx = nb.0 as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back(nb);
            }
        }
    }
}

fn bfs_collect(start: StripId, adj: &[Vec<StripId>], visited: &mut [bool]) -> Vec<StripId> {
    let mut queue = VecDeque::new();
    let mut component = Vec::new();
    visited[start.0 as usize] = true;
    queue.push_back(start);
    while let Some(curr) = queue.pop_front() {
        component.push(curr);
        for &nb in &adj[curr.0 as usize] {
            let idx = nb.0 as usize;
            if !visited[idx] {
                visited[idx] = true;
                queue.push_back(nb);
            }
        }
    }
    component.sort();
    component
}
