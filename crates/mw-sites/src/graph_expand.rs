//! 抽象地牢图文法展开与回溯耗尽时的简化子文法。
//!
//! 全部散列使用 `mw_worldgen::hash::hash3_versioned` 与 `0x5047_0000` 盐值段，
//! 严格保持节点数 `<= GRAPH_MAX_NODES`、入口至核心厅主线必达、中/大型地牢 `loops >= 1`。

use crate::graph::{AbstractGraph, DungeonSize, EdgeKind, NodeKind};
use mw_worldgen::hash::{below, hash3_versioned};

/// 按整数图文法规则展开地牢抽象任务图。
pub fn expand_grammar(seed: i64, site_id: u64, size: DungeonSize, levels: u8) -> AbstractGraph {
    let lvls = levels.clamp(1, 4);
    let mut g = AbstractGraph {
        nodes: Vec::new(),
        edges: Vec::new(),
        levels: lvls,
    };
    let spine_len = match size {
        DungeonSize::Small => 3usize,
        DungeonSize::Medium => 4usize,
        DungeonSize::Large => 5usize,
    };

    let mut level_spines: Vec<Vec<u16>> = Vec::with_capacity(usize::from(lvls));
    let mut prev_tail: Option<u16> = None;

    for l in 0..lvls {
        let mut spine = Vec::with_capacity(spine_len);
        for i in 0..spine_len {
            let h = hash3_versioned(1, seed, 0x5047_0002, site_id as i64, i64::from(l), i as i64);
            let kind = if l == 0 && i == 0 {
                NodeKind::Entrance
            } else if l == lvls - 1 && i == spine_len - 1 {
                NodeKind::CoreChamber
            } else {
                match below(h, 3) {
                    0 => NodeKind::Hall,
                    1 => NodeKind::Corridor,
                    _ => NodeKind::Challenge,
                }
            };
            let nid = g.push_node(seed, site_id, kind, l).unwrap();
            if let Some(&prev) = spine.last() {
                g.push_edge(prev, nid, EdgeKind::Main);
            }
            spine.push(nid);
        }
        if let Some(upper) = prev_tail {
            let shaft = g.push_node(seed, site_id, NodeKind::Shaft, l - 1).unwrap();
            g.push_edge(upper, shaft, EdgeKind::Vertical);
            g.push_edge(shaft, spine[0], EdgeKind::Vertical);
        }
        prev_tail = spine.last().copied();
        level_spines.push(spine);
    }

    // 多层地牢：每层添加至少 1 条侧翼竖井/捷径，自然形成跨层环路。
    for l in 0..(lvls - 1) {
        let upper_anchor = level_spines[usize::from(l)][0];
        let lower_anchor = *level_spines[usize::from(l + 1)].last().unwrap();
        if let Some(side_shaft) = g.push_node(seed, site_id, NodeKind::Shaft, l) {
            g.push_edge(upper_anchor, side_shaft, EdgeKind::Shortcut);
            g.push_edge(side_shaft, lower_anchor, EdgeKind::Loop);
        }
    }

    // 按规模添加侧翼密室（BranchVault）。
    let want_branches = match size {
        DungeonSize::Small | DungeonSize::Medium => 1usize,
        DungeonSize::Large => 2usize,
    };
    for l in 0..lvls {
        let spine = &level_spines[usize::from(l)];
        let inner_lo = usize::from(spine.len() > 2);
        let inner_hi = spine.len().saturating_sub(usize::from(spine.len() > 2));
        let candidates = &spine[inner_lo..inner_hi];
        for b in 0..want_branches {
            let h = hash3_versioned(1, seed, 0x5047_0003, site_id as i64, i64::from(l), b as i64);
            let mut host = candidates[below(h, candidates.len() as u64) as usize];
            if b > 0 && candidates.len() > 1 {
                let pick = (below(h, candidates.len() as u64) as usize + b) % candidates.len();
                host = candidates[pick];
            }
            if let Some(vault) = g.push_node(seed, site_id, NodeKind::BranchVault, l) {
                g.push_edge(host, vault, EdgeKind::Branch);
            }
        }
    }

    // 中/大型地牢：确保每层至少有一个同层回环捷径门（单层亦保证 loops >= 1）。
    if matches!(size, DungeonSize::Medium | DungeonSize::Large) {
        for (l, spine) in level_spines.iter().enumerate() {
            if spine.len() >= 3 {
                let h = hash3_versioned(
                    1,
                    seed,
                    0x5047_0004,
                    site_id as i64,
                    l as i64,
                    spine.len() as i64,
                );
                let early = spine[0];
                let late = spine[spine.len() - 1];
                if let Some(gate) = g.push_node(seed, site_id, NodeKind::ShortcutGate, l as u8) {
                    g.push_edge(late, gate, EdgeKind::Loop);
                    g.push_edge(gate, early, EdgeKind::Shortcut);
                    if matches!(size, DungeonSize::Large) && spine.len() >= 5 && below(h, 2) == 0 {
                        let mid = spine[2];
                        g.push_edge(mid, gate, EdgeKind::Shortcut);
                    }
                }
            }
        }
    }

    g.assign_depths();
    g
}

/// 回溯预算耗尽时使用的确定性简化子文法（缩短支线并保留硬性拓扑不变量）。
pub fn simplified_fallback(
    seed: i64,
    site_id: u64,
    size: DungeonSize,
    levels: u8,
) -> AbstractGraph {
    let lvls = levels.clamp(1, 4);
    let mut g = AbstractGraph {
        nodes: Vec::new(),
        edges: Vec::new(),
        levels: lvls,
    };
    let mut level_heads = Vec::with_capacity(usize::from(lvls));
    let mut level_tails = Vec::with_capacity(usize::from(lvls));
    let mut prev_tail: Option<u16> = None;

    for l in 0..lvls {
        let a_kind = if l == 0 {
            NodeKind::Entrance
        } else {
            NodeKind::Hall
        };
        let b_kind = if l == lvls - 1 {
            NodeKind::CoreChamber
        } else {
            NodeKind::Corridor
        };
        let a = g.push_node(seed, site_id, a_kind, l).unwrap();
        let mid = g.push_node(seed, site_id, NodeKind::Corridor, l).unwrap();
        let b = g.push_node(seed, site_id, b_kind, l).unwrap();
        g.push_edge(a, mid, EdgeKind::Main);
        g.push_edge(mid, b, EdgeKind::Main);
        if let Some(upper) = prev_tail {
            let s = g.push_node(seed, site_id, NodeKind::Shaft, l - 1).unwrap();
            g.push_edge(upper, s, EdgeKind::Vertical);
            g.push_edge(s, a, EdgeKind::Vertical);
        }
        level_heads.push(a);
        level_tails.push(b);
        prev_tail = Some(b);
    }

    for l in 0..(lvls - 1) {
        if let Some(side) = g.push_node(seed, site_id, NodeKind::Shaft, l) {
            g.push_edge(level_heads[usize::from(l)], side, EdgeKind::Shortcut);
            g.push_edge(side, level_tails[usize::from(l + 1)], EdgeKind::Loop);
        }
    }
    if matches!(size, DungeonSize::Medium | DungeonSize::Large) && g.loop_count() == 0 {
        if let Some(gate) = g.push_node(seed, site_id, NodeKind::ShortcutGate, 0) {
            g.push_edge(level_tails[0], gate, EdgeKind::Loop);
            g.push_edge(gate, level_heads[0], EdgeKind::Shortcut);
        }
    }
    g.assign_depths();
    g
}
