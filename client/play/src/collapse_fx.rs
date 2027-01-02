//! 砍树/爆破脱离簇掉落结算桥接与水流漂移耦合。
//!
//! 权威承重坍塌与刚体倾倒在 `mw-mod-voxel-sim::structural` 与 `mw-fleet::loose::collapse`，
//! 本模块负责：
//! 1. 按事件编号幂等映射断裂/定格簇为掉落收益（避免重放或读档重复发放）；
//! 2. 按 `mw-physics::medium::Waves` 轨道速度与河流流向，为漂浮脱离簇提供有界推力与阻尼。

use mw_physics::medium::Waves;
use mw_world::Coord;
use std::collections::BTreeSet;

/// 单项掉落收益。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollapseDropItem {
    /// 物品键（如 `base:log`、`base:cobble`）。
    pub item: &'static str,
    /// 数量。
    pub count: u32,
}

/// 脱离簇掉落结算输入事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollapseDropEvent {
    /// 唯一事件编号（用于幂等去重）。
    pub event_id: u64,
    /// 世界落点格坐标（64 位 `Coord`）。
    pub at: [Coord; 3],
    /// 原体素构成：`(方块键, 格数)`。
    pub blocks: Vec<(&'static str, u32)>,
}

/// 脱离簇掉落幂等台账。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CollapseLootLedger {
    settled: BTreeSet<u64>,
}

impl CollapseLootLedger {
    /// 结算一次断裂/定格事件的掉落；同一 `event_id` 仅发放一次。
    pub fn settle(&mut self, event: &CollapseDropEvent) -> Vec<CollapseDropItem> {
        if !self.settled.insert(event.event_id) {
            return Vec::new();
        }
        let mut drops = Vec::new();
        for &(block, count) in &event.blocks {
            if count == 0 {
                continue;
            }
            if let Some(item) = map_block_to_drop(block) {
                drops.push(CollapseDropItem { item, count });
            }
        }
        drops
    }

    /// 已结算事件总数。
    #[must_use]
    pub fn settled_count(&self) -> usize {
        self.settled.len()
    }
}

/// 把结构方块映射为伐木/爆破掉落物品。
#[must_use]
pub fn map_block_to_drop(block: &str) -> Option<&'static str> {
    match block {
        "base:log" | "base:oak_log" => Some("base:log"),
        "base:planks" => Some("base:planks"),
        "base:leaves" => Some("base:sapling"),
        "base:stone" | "base:cobble" => Some("base:cobble"),
        "base:dirt" | "base:grass" => Some("base:dirt"),
        "base:sand" => Some("base:sand"),
        _ => None,
    }
}

/// 单步水流与波浪对漂浮脱离簇的水平速度耦合。
///
/// 返回更新后的水平速度 `[vx, vz]`（格/秒），有界防止极端涌浪导致漂移飞出。
#[must_use]
pub fn apply_water_current_drag(
    pos: [f64; 3],
    vel_xz: [f64; 2],
    river_flow_xz: [f64; 2],
    waves: Waves,
    time_ms: u64,
    submerged_ratio: f64,
    dt: f64,
) -> [f64; 2] {
    if !dt.is_finite() || dt <= 0.0 || !submerged_ratio.is_finite() || submerged_ratio <= 0.0 {
        return vel_xz;
    }
    let ratio = submerged_ratio.clamp(0.0, 1.0);
    let wave_vel = waves.at(time_ms).map_or([0.0, 0.0], |frame| {
        let s = frame.sample(pos, pos[1]);
        [s.velocity[0], s.velocity[2]]
    });
    let target_x = river_flow_xz[0] + wave_vel[0];
    let target_z = river_flow_xz[1] + wave_vel[1];
    // 指数阻尼趋近水流目标速度，保证大/小步长一致且稳定。
    let k = 2.2 * ratio;
    let alpha = 1.0 - (-k * dt).exp();
    let nx = vel_xz[0] + (target_x - vel_xz[0]) * alpha;
    let nz = vel_xz[1] + (target_z - vel_xz[1]) * alpha;
    [nx.clamp(-12.0, 12.0), nz.clamp(-12.0, 12.0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loot_ledger_is_idempotent() {
        let mut ledger = CollapseLootLedger::default();
        let ev = CollapseDropEvent {
            event_id: 42,
            at: [10, 64, -20],
            blocks: vec![("base:log", 5), ("base:leaves", 2), ("base:unknown", 9)],
        };
        let first = ledger.settle(&ev);
        assert_eq!(
            first,
            vec![
                CollapseDropItem {
                    item: "base:log",
                    count: 5
                },
                CollapseDropItem {
                    item: "base:sapling",
                    count: 2
                },
            ]
        );
        let second = ledger.settle(&ev);
        assert!(second.is_empty());
        assert_eq!(ledger.settled_count(), 1);
    }

    #[test]
    fn river_and_waves_push_floating_debris_smoothly() {
        let waves = Waves::new(0.4, 9.81);
        let mut v = [0.0, 0.0];
        for step in 0..10 {
            v = apply_water_current_drag(
                [12.0, 64.0, 5.0],
                v,
                [2.5, 0.0],
                waves,
                step * 50,
                0.8,
                0.05,
            );
        }
        assert!(v[0] > 0.5, "expected downstream drift, got {v:?}");
        assert!(v[0].abs() <= 12.0 && v[1].abs() <= 12.0);
    }
}
