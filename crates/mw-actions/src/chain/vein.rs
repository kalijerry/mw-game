//! 矿石和原木连锁的候选规划。实际扣费跟随挖掘差量提交。

use mw_gear::vein_shape_mining::{
    plan_vein_mine, BlockKind, CellInfo, MineResources, VeinMiningSettings,
};
use mw_world::Coord;

use super::{is_log, is_ore, MAX_CHAIN};

/// 按现有世界上限和饱食预算选出矿石、原木连锁的额外格。
///
/// `inspect` 返回可读方块的名称与采集所需最低档位，`can_mine_at` 提供权威逐格保护。
pub fn select_vein<'a>(
    origin: [Coord; 3],
    (limit, fed): (usize, usize),
    (tool_tier, durability): (u8, u32),
    inspect: impl Fn([Coord; 3]) -> Option<(&'a str, u8)>,
    can_mine_at: impl Fn([Coord; 3]) -> bool,
) -> Vec<[Coord; 3]> {
    if limit == 0 || fed == 0 {
        return Vec::new();
    }
    // 规划器计入点中格。铭刻可能免除或增加磨损，候选规划只查保留值。
    // extend 试算点中格与额外格的完整磨损后才收录额外格。
    let mut config = VeinMiningSettings::default().to_mine_config(tool_tier, 0, 1);
    config.max_blocks = limit.saturating_add(1).min(usize::from(MAX_CHAIN));
    let resources = MineResources {
        remaining_durability: durability,
        satiety: u32::try_from(fed.saturating_add(1)).unwrap_or(u32::MAX),
    };
    let inspect = |pos| {
        let (id, hardness_level) = inspect(pos)?;
        let kind = if is_ore(id) {
            BlockKind::Ore
        } else if is_log(id) {
            BlockKind::Log
        } else {
            return None;
        };
        Some(CellInfo {
            id,
            kind,
            hardness_level,
        })
    };
    plan_vein_mine(origin, &config, resources, inspect, can_mine_at)
        .targets
        .into_iter()
        .skip(1)
        .collect()
}
