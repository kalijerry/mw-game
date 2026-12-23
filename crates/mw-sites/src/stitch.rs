//! 环路/捷径隧道缝合器与地牢组装入口。
//!
//! 对抽象图中尚未物理贴合的边运行有界局部 3D A* 或曼哈顿折线隧道缝合
//! （[`crate::stitch_path`]），发出带 `blend_shell: 1..=2` 的 [`CarveVolume`]；
//! 原语展开实现位于 [`crate::stitch_emit`] 并经本模块重导出。

use crate::foundation::CarveVolume;
use crate::graph::{AbstractGraph, DungeonSize, EdgeKind, NodeKind};
use crate::socket::{embed_dungeon, DockedLink, PlacedModule};
pub use crate::stitch_emit::layout_pieces;
pub(crate) use crate::stitch_path::merge_runs;
use crate::stitch_path::{outside_exit, stitch_path};
use mw_worldgen::hash::{below, hash3_versioned};
use std::collections::{BTreeMap, BTreeSet};

/// 房间内按种子确定性生成的微变体配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomVariant {
    /// 对应图节点标识。
    pub node_id: u16,
    /// 柱阵排列模式（`0` = 无，`1` = 四角柱，`2` = 双排柱）。
    pub pillars: u8,
    /// 是否为浅水淹没房间。
    pub flooded: bool,
    /// 是否有不阻断端口轴线的塌陷地板坑。
    pub collapsed_pit: bool,
    /// 机关/陈设槽位风格（`0` = 标准，`1` = 档案，`2` = 信号谜题，`3` = 祭坛）。
    pub slot_style: u8,
}

/// 已缝合的一条环路或捷径隧道。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TunnelSegment {
    /// 起点房间端口壁面坐标（用于穿透外墙）。
    pub from_port: [i16; 3],
    /// 终点房间端口壁面坐标（用于穿透外墙）。
    pub to_port: [i16; 3],
    /// 隧道起点（起点端口外侧 1 格）。
    pub from: [i16; 3],
    /// 隧道终点（终点端口外侧 1 格）。
    pub to: [i16; 3],
    /// 对应的抽象图边 `(from_node, to_node, kind)`。
    pub edge: (u16, u16, EdgeKind),
    /// 有序相邻中心路径点。
    pub path: Vec<[i16; 3]>,
    /// 关联的岩拱开挖体（`blend_shell` 保证位于 `1..=2`）。
    pub carve_volumes: Vec<CarveVolume>,
}

/// 完整组装后的立体地牢布局。
#[derive(Clone, Debug)]
pub struct DungeonLayout {
    /// 实际使用的抽象任务图。
    pub graph: AbstractGraph,
    /// 是否发生回溯预算耗尽降级。
    pub degraded: bool,
    /// 嵌入消耗的回溯次数。
    pub backtracks: u32,
    /// 已嵌入的房间模块（按 `node_id` 升序）。
    pub modules: Vec<PlacedModule>,
    /// 已物理贴合的端口门洞记录。
    pub docked: Vec<DockedLink>,
    /// 缝合后的环路/捷径隧道。
    pub tunnels: Vec<TunnelSegment>,
    /// 各房间微变体配置（按 `node_id` 升序）。
    pub variants: Vec<RoomVariant>,
    /// 整体相对三维包围盒 `[min, max]`（含）。
    pub bounds: [[i16; 3]; 2],
}

fn make_variant(seed: i64, site_id: u64, node_id: u16, kind: NodeKind, level: u8) -> RoomVariant {
    let h = hash3_versioned(
        1,
        seed,
        0x5047_0020,
        site_id as i64,
        i64::from(node_id),
        i64::from(level),
    );
    let pillars = if matches!(
        kind,
        NodeKind::Hall | NodeKind::CoreChamber | NodeKind::Challenge
    ) {
        below(h, 3) as u8
    } else {
        0
    };
    let flooded = matches!(kind, NodeKind::Challenge | NodeKind::Hall) && below(h >> 8, 5) == 0;
    let collapsed_pit =
        matches!(kind, NodeKind::Challenge | NodeKind::Corridor) && below(h >> 16, 4) == 0;
    let slot_style = below(h >> 24, 4) as u8;
    RoomVariant {
        node_id,
        pillars,
        flooded,
        collapsed_pit,
        slot_style,
    }
}

/// 组装完整立体地牢（抽象文法展开 → 3D 端口嵌入 → 隧道缝合 → 微变体生成）。
pub fn assemble_dungeon(seed: i64, site_id: u64, size: DungeonSize, levels: u8) -> DungeonLayout {
    let emb = embed_dungeon(seed, site_id, size, levels);
    let mut bounds = emb.modules[0].bounds;
    for m in &emb.modules[1..] {
        let [bmin, bmax] = &mut bounds;
        for a in 0..3 {
            bmin[a] = bmin[a].min(m.bounds[0][a]);
            bmax[a] = bmax[a].max(m.bounds[1][a]);
        }
    }
    let by_id: BTreeMap<u16, &PlacedModule> = emb.modules.iter().map(|m| (m.node_id, m)).collect();
    let mut docked_pairs = BTreeSet::new();
    for d in &emb.docked {
        docked_pairs.insert(if d.from < d.to {
            (d.from, d.to)
        } else {
            (d.to, d.from)
        });
    }
    let shell = [
        [bounds[0][0] - 2, bounds[0][1] - 3, bounds[0][2] - 2],
        [bounds[1][0] + 2, bounds[1][1] + 3, bounds[1][2] + 2],
    ];
    let mut tunnels = Vec::new();
    for e in &emb.graph.edges {
        let pair = if e.from < e.to {
            (e.from, e.to)
        } else {
            (e.to, e.from)
        };
        if docked_pairs.contains(&pair) {
            continue;
        }
        let (Some(ma), Some(mb)) = (by_id.get(&e.from), by_id.get(&e.to)) else {
            continue;
        };
        let (from_port, start) = outside_exit(ma, mb.origin);
        let (to_port, goal) = outside_exit(mb, ma.origin);
        let path = stitch_path(start, goal, &emb.modules, shell);
        let runs = merge_runs(&path);
        let shell_h = hash3_versioned(
            1,
            seed,
            0x5047_0021,
            site_id as i64,
            i64::from(e.from),
            i64::from(e.to),
        );
        let blend_shell = 1 + below(shell_h, 2) as u8;
        let carve_volumes = runs
            .iter()
            .map(|&(a, b)| CarveVolume {
                min: [
                    i64::from(a[0].min(b[0])),
                    i64::from(a[1].min(b[1])),
                    i64::from(a[2].min(b[2])),
                ],
                max: [
                    i64::from(a[0].max(b[0])),
                    i64::from(a[1].max(b[1]) + 2),
                    i64::from(a[2].max(b[2])),
                ],
                blend_shell,
                arch_top: true,
            })
            .collect();
        for &p in &path {
            let [bmin, bmax] = &mut bounds;
            for a in 0..3 {
                bmin[a] = bmin[a].min(p[a] - 1);
                bmax[a] = bmax[a].max(p[a] + 3);
            }
        }
        tunnels.push(TunnelSegment {
            from_port,
            to_port,
            from: start,
            to: goal,
            edge: (e.from, e.to, e.kind),
            path,
            carve_volumes,
        });
    }
    let variants = emb
        .modules
        .iter()
        .map(|m| {
            let n = &emb.graph.nodes[m.node_id as usize];
            make_variant(seed, site_id, m.node_id, n.kind, n.level)
        })
        .collect();
    DungeonLayout {
        graph: emb.graph,
        degraded: emb.degraded,
        backtracks: emb.backtracks,
        modules: emb.modules,
        docked: emb.docked,
        tunnels,
        variants,
        bounds,
    }
}
