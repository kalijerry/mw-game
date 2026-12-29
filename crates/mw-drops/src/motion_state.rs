//! 掉落物运行期运动状态标志位与合并事件契约（不落盘，仅驻留运行期侧表）。
//!
//! 5 位运动标志位与场景层及高频同步协议逐位对齐：
//! - `FLAG_ON_GROUND` (`0x01`)：当前处于支撑面接触态。
//! - `FLAG_IN_FLUID` (`0x02`)：当前处于液体介质内。
//! - `FLAG_BOUNCED` (`0x04`)：单调度步内发生过弹性回弹（脉冲）。
//! - `FLAG_SLEEPING` (`0x08`)：运行期休眠态（读档默认唤醒）。
//! - `FLAG_MERGED` (`0x10`)：单调度步内作为保留堆发生过合并（脉冲）。

/// 当前位于支撑面接触态。
pub const FLAG_ON_GROUND: u8 = 1 << 0;
/// 当前位于液体介质内。
pub const FLAG_IN_FLUID: u8 = 1 << 1;
/// 单调度步内发生过回弹（脉冲位，步前清除）。
pub const FLAG_BOUNCED: u8 = 1 << 2;
/// 运行期休眠态（仅内存态，不落盘）。
pub const FLAG_SLEEPING: u8 = 1 << 3;
/// 单调度步内作为保留堆发生过合并（脉冲位，步前清除）。
pub const FLAG_MERGED: u8 = 1 << 4;

/// 单个调度步前需要清零的瞬态脉冲位掩码。
pub(crate) const PULSE_FLAGS_MASK: u8 = FLAG_BOUNCED | FLAG_MERGED;

/// 单个掉落物的运行期运动状态（稀疏保存在 `Drops::motion`，不写入存档字节）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DropMotionState {
    /// 运行期状态标志位（见 `FLAG_*` 常量）。
    pub flags: u8,
    /// 当前调度步累计的最大撞击法向速率（格/秒）。
    pub impact_speed: f32,
    /// 连续静止物理步计数。
    pub rest_steps: u16,
}

impl DropMotionState {
    /// 清除单调度步脉冲位（`FLAG_BOUNCED | FLAG_MERGED`）并归零 `impact_speed`。
    pub fn clear_pulses(&mut self) {
        self.flags &= !PULSE_FLAGS_MASK;
        self.impact_speed = 0.0;
    }

    /// 是否与默认唤醒空态完全一致，用于保持侧表稀疏。
    pub fn is_default(&self) -> bool {
        self.flags == 0 && self.impact_speed == 0.0 && self.rest_steps == 0
    }
}

/// 单次掉落物合并事件（不落盘，供上层同步脉冲与合并动画消费）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DropMerged {
    /// 保留下来的目标堆编号。
    pub survivor_id: u64,
    /// 被吸收（全部或部分合并）的来源堆编号。
    pub absorbed_id: u64,
    /// 合并发生时保留堆的世界位置（格）。
    pub pos: [f64; 3],
    /// 合并的物品编号。
    pub item: u32,
    /// 本次实际转移的件数。
    pub count: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Drops, Field};
    use mw_coord::Coord;

    struct FlatFloor;
    impl Field for FlatFloor {
        fn solid(&self, cell: [Coord; 3]) -> bool {
            cell[1] <= 0
        }
        fn wet(&self, _cell: [Coord; 3]) -> bool {
            false
        }
        fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
            [0.0; 2]
        }
    }

    #[test]
    fn flag_bits_match_contract() {
        assert_eq!(FLAG_ON_GROUND, 0x01);
        assert_eq!(FLAG_IN_FLUID, 0x02);
        assert_eq!(FLAG_BOUNCED, 0x04);
        assert_eq!(FLAG_SLEEPING, 0x08);
        assert_eq!(FLAG_MERGED, 0x10);
    }

    #[test]
    fn pulse_clear_wake_prune_drain_and_restore_keep_save_clean() {
        let mut drops = Drops::new();
        let a = drops.spawn([0.5, 2.0, 0.5], [0.0; 3], 1, 2, 0.0).unwrap();
        let b = drops.spawn([2.5, 2.0, 0.5], [0.0; 3], 2, 1, 0.0).unwrap();
        let saved_before = drops.to_bytes();

        drops.motion.insert(
            a,
            DropMotionState {
                flags: FLAG_ON_GROUND | FLAG_BOUNCED | FLAG_MERGED | FLAG_SLEEPING,
                impact_speed: 4.5,
                rest_steps: 12,
            },
        );
        drops.motion.insert(
            b,
            DropMotionState {
                flags: FLAG_BOUNCED,
                impact_speed: 2.0,
                rest_steps: 0,
            },
        );
        drops.pending_merged.push(DropMerged {
            survivor_id: a,
            absorbed_id: b,
            pos: [0.5, 2.0, 0.5],
            item: 1,
            count: 1,
        });

        assert_eq!(drops.to_bytes(), saved_before);

        drops.clear_step_pulses();
        let sa = drops.motion_state(a);
        assert_eq!(sa.flags, FLAG_ON_GROUND | FLAG_SLEEPING);
        assert_eq!(sa.impact_speed, 0.0);
        assert_eq!(sa.rest_steps, 12);
        assert_eq!(drops.motion_state(b), DropMotionState::default());
        assert!(!drops.motion.contains_key(&b));

        drops.wake_drop(a);
        let sa = drops.motion_state(a);
        assert_eq!(sa.flags, FLAG_ON_GROUND);
        assert_eq!(sa.rest_steps, 0);

        let drained = drops.drain_merged();
        assert_eq!(drained.len(), 1);
        assert!(drops.drain_merged().is_empty());

        let _ = drops.take(a, 2);
        assert!(!drops.motion.contains_key(&a));

        drops.motion.insert(
            b,
            DropMotionState {
                flags: FLAG_IN_FLUID,
                impact_speed: 0.0,
                rest_steps: 0,
            },
        );
        drops.tick(1.0 / 120.0, &FlatFloor, &|_| 64);
        drops.restore(&saved_before).unwrap();
        assert!(drops.motion.is_empty());
        assert!(drops.pending_merged.is_empty());
        assert_eq!(drops.motion_state(b), DropMotionState::default());
    }

    #[test]
    fn prune_removes_expired_and_merged_drop_motion_entries() {
        let mut drops = Drops::new();
        let kept = drops.spawn([0.5, 2.0, 0.5], [0.0; 3], 1, 1, 0.0).unwrap();
        let merged = drops.spawn([0.6, 2.0, 0.5], [0.0; 3], 1, 2, 0.0).unwrap();
        let expired = drops.spawn([8.5, 2.0, 0.5], [0.0; 3], 2, 1, 0.0).unwrap();
        drops.motion.insert(
            merged,
            DropMotionState {
                flags: FLAG_SLEEPING | FLAG_ON_GROUND,
                impact_speed: 0.0,
                rest_steps: 18,
            },
        );
        drops.motion.insert(
            expired,
            DropMotionState {
                flags: FLAG_ON_GROUND,
                impact_speed: 1.5,
                rest_steps: 4,
            },
        );
        if let Some(d) = drops.list.iter_mut().find(|d| d.id == expired) {
            d.age = drops.params.lifetime;
        }
        drops.tick(1.0 / 120.0, &FlatFloor, &|_| 64);
        assert!(drops.get(kept).is_some());
        assert!(drops.get(merged).is_none());
        assert!(drops.get(expired).is_none());
        assert!(!drops.motion.contains_key(&merged));
        assert!(!drops.motion.contains_key(&expired));
    }
}
