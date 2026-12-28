//! 扳手（`wrench`、`tool_wrench`）对方块做什么：右键换朝向，潜行右键整个拆下。
//!
//! 只做判断：拆下走挖掘那条路（机器里的东西照挖掘掉出来），换朝向由服务端改写地形，
//! 同一台机器换朝向时工厂线保留里面的东西。

use mw_world::{BlockDef, BlockId, BlockRegistry, Body, StateKind};

/// 两把通用扳手的物品键。
pub const WRENCHES: [&str; 2] = ["wrench", "tool_wrench"];

/// 分朝向、没有整机外形的工业方块（族的本名，不带 `base:`）。
const FACED_LINE: [&str; 4] = ["conveyor", "robot_arm", "quarry", "cobble_maker"];

/// `item` 是不是扳手。
pub fn is_wrench(item: &str) -> bool {
    WRENCHES.contains(&item)
}

fn short(name: &str) -> &str {
    let name = name.strip_prefix("base:").unwrap_or(name);
    name.split(':').next().unwrap_or(name)
}

/// 潜行右键能整个拆下的方块：机器和能开窗的设备、传动件、传送带、电缆和管道。门和床除外。
pub fn wrench_removes(def: &BlockDef) -> bool {
    let name = short(&def.name);
    let furniture = name.contains("door") || name == "bed" || name.starts_with("bed_");
    let line = ["drive_shaft", "gearbox"].contains(&name)
        || FACED_LINE.contains(&name)
        || name.contains("cable")
        || name.contains("pipe");
    !furniture && (def.body.is_some() || def.usable || line)
}

/// 从 `block` 起按扳手顺序排的其余朝向；没有朝向可换时为空。整机给主格的编号。
pub fn wrench_turns(blocks: &dyn BlockRegistry, block: BlockId) -> Vec<BlockId> {
    let (Some(def), Some(state)) = (blocks.def(block), blocks.state(block)) else {
        return Vec::new();
    };
    let name = short(&def.name);
    let turns = match state.kind {
        StateKind::Facing4 => matches!(def.body, Some(Body::Home(_))) || FACED_LINE.contains(&name),
        StateKind::Axis => name == "drive_shaft",
        _ => false,
    };
    if !turns {
        return Vec::new();
    }
    let count = state.kind.variants();
    (1..count)
        .map(|k| BlockId(state.first.0 + u32::from((state.index + k) % count)))
        .collect()
}
