//! 启发式 DFS 有界回溯嵌入求解器与确定性降级。
//!
//! 预算耗尽时自动降级至 [`simplified_fallback`]；若降级图在剩余预算内仍受阻，
//! 确定性退回无碰撞直线脊柱摆位，保证任意种子 100% 收敛且无 panic。

use crate::graph::{
    expand_grammar, simplified_fallback, AbstractGraph, DungeonSize, EdgeKind, NodeKind,
};
use crate::ir::Rot4;
use crate::socket::{
    aabb_intersects_padded, manhattan3, rotate_xz, rotated_bounds, Dir6, DockedLink, Embedding,
    PlacedModule, ALL_ROT4, LEVEL_HEIGHT, MAX_BACKTRACKS,
};
use crate::templates::template_for;
use mw_worldgen::hash::hash3_versioned;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

struct Task {
    parent: u16,
    child: u16,
    edge_kind: EdgeKind,
}

fn build_tasks(graph: &AbstractGraph) -> Vec<Task> {
    let n = graph.nodes.len();
    let mut adj: Vec<Vec<(u16, EdgeKind)>> = vec![Vec::new(); n];
    for e in &graph.edges {
        adj[e.from as usize].push((e.to, e.kind));
        adj[e.to as usize].push((e.from, e.kind));
    }
    let prio = |k: EdgeKind| match k {
        EdgeKind::Main => 0u8,
        EdgeKind::Vertical => 1,
        EdgeKind::Branch => 2,
        EdgeKind::Shortcut => 3,
        EdgeKind::Loop => 4,
    };
    let start = graph.entrance();
    let mut seen = vec![false; n];
    seen[start as usize] = true;
    let mut pq = BinaryHeap::new();
    let key =
        |u: u16, v: u16, k: EdgeKind| Reverse((graph.nodes[v as usize].level, prio(k), u, v, k));
    for &(v, k) in &adj[start as usize] {
        pq.push(key(start, v, k));
    }
    let mut tasks = Vec::with_capacity(n.saturating_sub(1));
    while let Some(Reverse((_, _, u, v, k))) = pq.pop() {
        if !seen[v as usize] {
            seen[v as usize] = true;
            tasks.push(Task {
                parent: u,
                child: v,
                edge_kind: k,
            });
            for &(nx, nk) in &adj[v as usize] {
                if !seen[nx as usize] {
                    pq.push(key(v, nx, nk));
                }
            }
        }
    }
    tasks
}

fn fits(placed: &[Option<PlacedModule>], parent: u16, bounds: [[i16; 3]; 2]) -> bool {
    placed.iter().flatten().all(|m| {
        let pad = if m.node_id == parent { 0 } else { 1 };
        !aabb_intersects_padded(bounds, m.bounds, pad)
    })
}

struct Solver<'a> {
    seed: i64,
    graph: &'a AbstractGraph,
    tasks: &'a [Task],
    placed: Vec<Option<PlacedModule>>,
    used_ports: BTreeSet<(u16, usize)>,
    docked: Vec<DockedLink>,
    backtracks: u32,
    budget: u32,
}

impl<'a> Solver<'a> {
    fn dfs(&mut self, idx: usize) -> bool {
        if idx >= self.tasks.len() {
            return true;
        }
        if self.backtracks >= self.budget {
            return false;
        }
        let task = &self.tasks[idx];
        let Some(parent_mod) = self.placed[task.parent as usize] else {
            return false;
        };
        let child_node = &self.graph.nodes[task.child as usize];
        let child_tpl = template_for(child_node.kind);
        let ent_origin = self.placed[self.graph.entrance() as usize]
            .map(|m| m.origin)
            .unwrap_or([0, 0, 0]);
        let target_y = -(i16::from(child_node.level)) * LEVEL_HEIGHT;

        let mut cands = Vec::new();
        let mut seen_geom: BTreeSet<(usize, [i16; 3], [[i16; 3]; 2])> = BTreeSet::new();
        for (pi, &pp) in parent_mod.template.ports.iter().enumerate() {
            if self.used_ports.contains(&(task.parent, pi)) {
                continue;
            }
            let (wp, pdir) = parent_mod.world_port(pi);
            if matches!(pdir, Dir6::PosY | Dir6::NegY) {
                continue;
            }
            let pn = pdir.normal();
            for &rot in &ALL_ROT4 {
                for (ci, &cp) in child_tpl.ports.iter().enumerate() {
                    if !pp.class.compatible(cp.class) || cp.dir.rotate(rot) != pdir.opposite() {
                        continue;
                    }
                    let rcp = rotate_xz(cp.local, rot);
                    // 预留 2 格门廊净距，使走廊两侧有充足空间挂载支线与竖井且全室满足 ≥1 格墙距。
                    let target_cp = [wp[0] + pn[0] * 3, wp[1] + pn[1] * 3, wp[2] + pn[2] * 3];
                    let origin = [
                        target_cp[0] - rcp[0],
                        target_cp[1] - rcp[1],
                        target_cp[2] - rcp[2],
                    ];
                    if origin[1] != target_y {
                        continue;
                    }
                    let bounds = rotated_bounds(origin, child_tpl.min, child_tpl.max, rot);
                    if !seen_geom.insert((pi, origin, bounds)) {
                        continue;
                    }
                    if !fits(&self.placed, task.parent, bounds) {
                        continue;
                    }
                    let dist = manhattan3(origin, ent_origin);
                    let clearance = self
                        .placed
                        .iter()
                        .flatten()
                        .filter(|m| m.node_id != task.parent)
                        .map(|m| manhattan3(origin, m.origin))
                        .min()
                        .unwrap_or(dist);
                    let score = match task.edge_kind {
                        EdgeKind::Main | EdgeKind::Vertical => dist + clearance,
                        EdgeKind::Branch | EdgeKind::Shortcut | EdgeKind::Loop => clearance,
                    };
                    let tie = hash3_versioned(
                        1,
                        self.seed,
                        0x5047_0010,
                        i64::from(task.child),
                        pi as i64,
                        ci as i64 + (rot as i64) * 17,
                    );
                    let pm = PlacedModule {
                        node_id: task.child,
                        template: child_tpl,
                        origin,
                        rot,
                        bounds,
                    };
                    let link = DockedLink {
                        from: task.parent,
                        to: task.child,
                        from_pos: wp,
                        to_pos: target_cp,
                        dir: pdir,
                        w: pp.w.min(cp.w),
                        h: pp.h.min(cp.h),
                    };
                    cands.push((score, tie, pi, ci, pm, link));
                }
            }
        }
        cands.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

        for (_, _, pi, ci, pm, link) in cands {
            self.placed[task.child as usize] = Some(pm);
            self.used_ports.insert((task.parent, pi));
            self.used_ports.insert((task.child, ci));
            self.docked.push(link);
            if self.dfs(idx + 1) {
                return true;
            }
            self.docked.pop();
            self.used_ports.remove(&(task.child, ci));
            self.used_ports.remove(&(task.parent, pi));
            self.placed[task.child as usize] = None;
            self.backtracks += 1;
            if self.backtracks >= self.budget {
                return false;
            }
        }
        false
    }
}

fn try_embed(seed: i64, graph: &AbstractGraph, budget: u32) -> (Option<Embedding>, u32) {
    let tasks = build_tasks(graph);
    let ent = graph.entrance();
    let tpl = template_for(graph.nodes[ent as usize].kind);
    let origin = [0, 0, 0];
    let root = PlacedModule {
        node_id: ent,
        template: tpl,
        origin,
        rot: Rot4::R0,
        bounds: rotated_bounds(origin, tpl.min, tpl.max, Rot4::R0),
    };
    let mut placed = vec![None; graph.nodes.len()];
    placed[ent as usize] = Some(root);
    let mut solver = Solver {
        seed,
        graph,
        tasks: &tasks,
        placed,
        used_ports: BTreeSet::new(),
        docked: Vec::new(),
        backtracks: 0,
        budget,
    };
    if solver.dfs(0) {
        let mut modules: Vec<PlacedModule> = solver.placed.into_iter().flatten().collect();
        modules.sort_by_key(|m| m.node_id);
        let emb = Embedding {
            graph: graph.clone(),
            degraded: false,
            backtracks: solver.backtracks,
            modules,
            docked: solver.docked,
        };
        (Some(emb), solver.backtracks)
    } else {
        (None, solver.backtracks)
    }
}

/// 展开抽象图并执行有界回溯 3D 嵌入；预算耗尽时确定性降级至简化子文法。
pub fn embed_dungeon(seed: i64, site_id: u64, size: DungeonSize, levels: u8) -> Embedding {
    let primary = expand_grammar(seed, site_id, size, levels);
    let (res, used) = try_embed(seed, &primary, MAX_BACKTRACKS);
    if let Some(emb) = res {
        return emb;
    }
    let fallback = simplified_fallback(seed, site_id, size, levels);
    let rem = MAX_BACKTRACKS.saturating_sub(used);
    if let (Some(mut emb), used2) = try_embed(seed, &fallback, rem.max(1)) {
        emb.degraded = true;
        emb.backtracks = used.saturating_add(used2).min(MAX_BACKTRACKS);
        return emb;
    }
    straight_spine_embed(fallback, used.min(MAX_BACKTRACKS))
}

fn straight_spine_embed(graph: AbstractGraph, backtracks: u32) -> Embedding {
    let mut modules = Vec::with_capacity(graph.nodes.len());
    let mut cursor_x: i16 = 0;
    let mut lane_by_lvl: BTreeMap<u8, i16> = BTreeMap::new();
    for node in &graph.nodes {
        let tpl = template_for(node.kind);
        let y = -(i16::from(node.level)) * LEVEL_HEIGHT;
        let z = if matches!(node.kind, NodeKind::BranchVault | NodeKind::ShortcutGate) {
            let off = lane_by_lvl.entry(node.level).or_insert(20);
            let cur = *off;
            *off += 14;
            cur
        } else {
            0
        };
        let half_x = (tpl.max[0] - tpl.min[0]) / 2;
        let origin = if z == 0 {
            let ox = cursor_x + half_x + 1;
            cursor_x = ox + half_x + 1;
            [ox, y, 0]
        } else {
            [cursor_x / 2, y, z]
        };
        modules.push(PlacedModule {
            node_id: node.id,
            template: tpl,
            origin,
            rot: Rot4::R0,
            bounds: rotated_bounds(origin, tpl.min, tpl.max, Rot4::R0),
        });
    }
    modules.sort_by_key(|m| m.node_id);
    Embedding {
        graph,
        degraded: true,
        backtracks,
        modules,
        docked: Vec::new(),
    }
}
