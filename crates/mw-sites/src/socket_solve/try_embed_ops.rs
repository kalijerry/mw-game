//! 从 `socket_solve` 拆出：`try_embed`、`embed_dungeon`、`straight_spine_embed`。

use super::*;

pub(super) fn try_embed(seed: i64, graph: &AbstractGraph, budget: u32) -> (Option<Embedding>, u32) {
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
    let mut s = Solver {
        seed,
        graph,
        tasks: &tasks,
        placed,
        used_ports: BTreeSet::new(),
        docked: Vec::new(),
        backtracks: 0,
        budget,
    };
    if !s.dfs(0) {
        return (None, s.backtracks);
    }
    let mut modules: Vec<PlacedModule> = s.placed.into_iter().flatten().collect();
    modules.sort_by_key(|m| m.node_id);
    let emb = Embedding {
        graph: graph.clone(),
        degraded: false,
        backtracks: s.backtracks,
        modules,
        docked: s.docked,
    };
    (Some(emb), s.backtracks)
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
    if rem > 0 {
        if let (Some(mut emb), used2) = try_embed(seed, &fallback, rem) {
            emb.degraded = true;
            emb.backtracks = used.saturating_add(used2);
            return emb;
        }
    }
    straight_spine_embed(fallback, used.min(MAX_BACKTRACKS))
}

pub(super) fn straight_spine_embed(graph: AbstractGraph, backtracks: u32) -> Embedding {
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
