//! 活塞臂伸缩与推动块的客户端平滑插值状态（仅依据世界变更事件推导，无协议改动、不进存档）。
//!
//! 高频脉冲切换时同格动作原地合并，活动条目封顶 [`MAX_ACTIVE_ANIMS`] 避免卡顿与无界增长。

use mw_circuit::{piston_face_from_block_name, FACES};
use mw_sandbox::signal_names::is_piston_head;
use mw_world::{BlockPos, BlockRegistry, WorldEvent};
use std::collections::{BTreeMap, VecDeque};

/// 活塞臂与推动块单次插值持续的游戏毫秒数（两拍）。
pub const PISTON_ANIM_MS: u64 = 100;
/// 同一维度同时跟踪的最大插值动画数。
pub const MAX_ACTIVE_ANIMS: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Anim {
    start_ms: u64,
    from: [f64; 3],
    to: [f64; 3],
}

/// 当前维度的活塞伸缩插值采样表。
#[derive(Clone, Debug, Default)]
pub(crate) struct PistonAnims {
    entries: BTreeMap<BlockPos, Anim>,
    order: VecDeque<BlockPos>,
}

impl PistonAnims {
    /// 依据本帧世界变更事件记录新发起的活塞伸出/收回动画，并对同格高频切换原地合并。
    pub(crate) fn note(&mut self, reg: &dyn BlockRegistry, events: &[WorldEvent], now_ms: u64) {
        for event in events {
            let WorldEvent::BlockChanged { pos, old, new } = *event else {
                continue;
            };
            let old_name = reg.def(old).map_or("", |d| d.name.as_str());
            let new_name = reg.def(new).map_or("", |d| d.name.as_str());
            if is_piston_head(new_name) {
                if let Some(dir) = piston_face_from_block_name(new_name).and_then(|f| FACES.get(f))
                {
                    let delta = dir.map(|v| v as f64);
                    self.push(pos, now_ms, [-delta[0], -delta[1], -delta[2]], [0.0; 3]);
                }
            } else if is_piston_head(old_name) {
                if let Some(dir) = piston_face_from_block_name(old_name).and_then(|f| FACES.get(f))
                {
                    let delta = dir.map(|v| v as f64);
                    self.push(pos, now_ms, [0.0; 3], [-delta[0], -delta[1], -delta[2]]);
                }
            }
        }
        self.prune(now_ms);
    }

    fn push(&mut self, pos: BlockPos, now_ms: u64, from: [f64; 3], to: [f64; 3]) {
        let anim = Anim {
            start_ms: now_ms,
            from,
            to,
        };
        if let Some(slot) = self.entries.get_mut(&pos) {
            // 高频切换原地合并，避免堆积旧条目。
            *slot = anim;
            return;
        }
        while self.entries.len() >= MAX_ACTIVE_ANIMS {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            self.entries.remove(&oldest);
        }
        self.entries.insert(pos, anim);
        self.order.push_back(pos);
    }

    fn prune(&mut self, now_ms: u64) {
        self.entries
            .retain(|_, a| now_ms.saturating_sub(a.start_ms) < PISTON_ANIM_MS);
        let entries = &self.entries;
        self.order.retain(|p| entries.contains_key(p));
    }

    /// 采样 `pos` 在 `now_ms` 时刻的平滑偏移量；动画结束或无动画时返回 `None`。
    pub(crate) fn sample(&mut self, pos: BlockPos, now_ms: u64) -> Option<[f64; 3]> {
        self.prune(now_ms);
        let a = self.entries.get(&pos)?;
        let t = (now_ms.saturating_sub(a.start_ms) as f64 / PISTON_ANIM_MS as f64).clamp(0.0, 1.0);
        Some([
            a.from[0] + (a.to[0] - a.from[0]) * t,
            a.from[1] + (a.to[1] - a.from[1]) * t,
            a.from[2] + (a.to[2] - a.from[2]) * t,
        ])
    }

    /// 当前活跃插值条目数。
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

impl crate::game::VoxelGame {
    /// 采样指定格活塞臂在当前画面时刻的平滑插值偏移量。
    pub fn piston_anim_offset(&mut self, pos: BlockPos) -> Option<[f64; 3]> {
        let now = self.picture_ms();
        self.dim.rigs.pistons.sample(pos, now)
    }

    /// 当前维度活跃的活塞插值动画数量（封顶 [`MAX_ACTIVE_ANIMS`]）。
    pub fn piston_anim_count(&self) -> usize {
        self.dim.rigs.pistons.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_circuit::register_piston_blocks;
    use mw_sandbox::signal_names::PISTON_HEAD_BLOCK;
    use mw_world::{Registry, AIR};

    #[test]
    fn interpolates_coalesces_and_caps_rapid_toggles() {
        let mut reg = Registry::new();
        register_piston_blocks(&mut reg).unwrap();
        let head = reg.lookup(&format!("{PISTON_HEAD_BLOCK}:east")).unwrap();
        let mut anims = PistonAnims::default();
        let pos = BlockPos::new(10, 5, 0);

        // 伸出动画在半程处于 -0.5，在 100ms 结束。
        anims.note(
            &reg,
            &[WorldEvent::BlockChanged {
                pos,
                old: AIR,
                new: head,
            }],
            100,
        );
        assert_eq!(anims.sample(pos, 150), Some([-0.5, 0.0, 0.0]));
        assert_eq!(anims.sample(pos, 200), None);

        // 同格高频切换原地合并，仅保留 1 条。
        anims.note(
            &reg,
            &[
                WorldEvent::BlockChanged {
                    pos,
                    old: AIR,
                    new: head,
                },
                WorldEvent::BlockChanged {
                    pos,
                    old: head,
                    new: AIR,
                },
            ],
            300,
        );
        assert_eq!(anims.len(), 1);
        assert_eq!(anims.sample(pos, 350), Some([-0.5, 0.0, 0.0]));

        // 超过 MAX_ACTIVE_ANIMS 时裁剪最旧条目，避免高频场景卡顿。
        let burst: Vec<_> = (0..(MAX_ACTIVE_ANIMS as i64 + 20))
            .map(|x| WorldEvent::BlockChanged {
                pos: BlockPos::new(x, 8, 0),
                old: AIR,
                new: head,
            })
            .collect();
        anims.note(&reg, &burst, 500);
        assert_eq!(anims.len(), MAX_ACTIVE_ANIMS);
    }
}
