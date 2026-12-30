//! 客户端钓鱼浮漂镜像与水花轨迹/咬钩表现事件生成。
//! 仅服务渲染与音效，不写回模拟状态或存档；世界坐标全程使用 64 位 [`Coord`]。

use crate::fx_events::FxEvent;
use crate::VoxelGame;
use mw_sandbox::fishing::{
    bobber_display_offset_mm, catenary_line_mm, trail_point_mm, BobberState, TRAIL_LEAD_MS,
};
use mw_world::{ChunkPos, Coord};
use std::collections::BTreeMap;

/// 咬钩前水花轨迹粒子的发射间隔（毫秒）。
const TRAIL_STEP_MS: u64 = 110;

/// 客户端保存的一枚可见钓鱼浮漂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BobberView {
    /// 服务端实体编号。
    pub id: u64,
    /// 抛竿玩家编号。
    pub owner: u64,
    /// 浮漂 64 位毫米坐标。
    pub pos_mm: [Coord; 3],
    /// 速度（毫米每秒）。
    pub vel_mm_s: [i32; 3],
    /// 当前阶段。
    pub state: BobberState,
    /// 咬钩时刻（游戏毫秒）。
    pub bite_at_ms: u64,
    /// 水花轨迹种子。
    pub trail_seed: u64,
    /// 是否位于开放水域。
    pub open_water: bool,
}

impl BobberView {
    /// 从联机原始字段构造浮漂视图（避免上层额外依赖规则包）。
    #[allow(clippy::too_many_arguments)]
    pub fn from_raw(
        id: u64,
        owner: u64,
        pos_mm: [Coord; 3],
        vel_mm_s: [i32; 3],
        state: u8,
        bite_at_ms: u64,
        trail_seed: u64,
        open_water: bool,
    ) -> Option<Self> {
        Some(Self {
            id,
            owner,
            pos_mm,
            vel_mm_s,
            state: BobberState::from_u8(state)?,
            bite_at_ms,
            trail_seed,
            open_water,
        })
    }

    /// 给定当前游戏时刻 `now_ms`，计算带水面浮沉或咬钩猛沉后的显示世界坐标（米）。
    pub fn render_pos(&self, now_ms: u64) -> [f64; 3] {
        let dy = bobber_display_offset_mm(self.state, now_ms, self.bite_at_ms);
        [
            self.pos_mm[0] as f64 / 1_000.0,
            self.pos_mm[1].saturating_add(dy) as f64 / 1_000.0,
            self.pos_mm[2] as f64 / 1_000.0,
        ]
    }

    /// 计算从杆尖世界坐标 `from` 到浮漂 `to` 的垂弧钓线采样点（米）。
    pub fn line_points(from: [f64; 3], to: [f64; 3], segments: usize) -> Vec<[f64; 3]> {
        let from_mm = from.map(|v| (v * 1_000.0).round() as Coord);
        let to_mm = to.map(|v| (v * 1_000.0).round() as Coord);
        catenary_line_mm(from_mm, to_mm, segments)
            .into_iter()
            .map(|p| p.map(|v| v as f64 / 1_000.0))
            .collect()
    }
}

/// 跨帧去重状态：只在状态切换与轨迹节拍处生成表现事件。
#[derive(Default)]
pub(crate) struct BobberFxState {
    seen: BTreeMap<u64, BobberState>,
    trail_at: BTreeMap<u64, u64>,
}

impl VoxelGame {
    /// 安装服务端某区块的浮漂集合；空表表示清空该区块的浮漂。
    pub fn set_remote_bobbers(&mut self, pos: ChunkPos, bobbers: Vec<BobberView>) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if bobbers.is_empty() {
            state.bobbers.remove(&pos);
        } else {
            state.bobbers.insert(pos, bobbers);
        }
    }

    /// 读取当前全部可见钓鱼浮漂。
    pub fn bobbers(&self) -> Vec<BobberView> {
        let Some(state) = &self.remote_life else {
            return Vec::new();
        };
        state.bobbers.values().flatten().copied().collect()
    }

    /// 在 `collect_fx_events` 中收集入水溅花、逼近浮漂的水花轨迹粒子与咬钩气泡/水花事件。
    pub(crate) fn collect_fishing_fx(&mut self, out: &mut Vec<FxEvent>) {
        let now_ms = self.global_time_ms();
        let Some(state) = &mut self.remote_life else {
            return;
        };
        let active: Vec<BobberView> = state.bobbers.values().flatten().copied().collect();
        let fx = &mut state.bobber_fx;
        fx.seen.retain(|id, _| active.iter().any(|b| b.id == *id));
        fx.trail_at
            .retain(|id, _| active.iter().any(|b| b.id == *id));

        for b in active {
            let prev = fx.seen.insert(b.id, b.state);
            let at = b.render_pos(now_ms);
            if prev == Some(BobberState::Flying) && b.state != BobberState::Flying {
                out.push(FxEvent::FishingSplash { at, strength: 1.0 });
            }
            match b.state {
                BobberState::Trail => {
                    let due = fx.trail_at.get(&b.id).copied().unwrap_or(0);
                    if now_ms >= due {
                        fx.trail_at
                            .insert(b.id, now_ms.saturating_add(TRAIL_STEP_MS));
                        let start = b.bite_at_ms.saturating_sub(TRAIL_LEAD_MS);
                        let span = TRAIL_LEAD_MS.max(1);
                        let prog = (now_ms.saturating_sub(start).saturating_mul(1_000) / span)
                            .min(1_000) as u32;
                        let p_mm = trail_point_mm(b.pos_mm, b.trail_seed, prog);
                        let p = p_mm.map(|v| v as f64 / 1_000.0);
                        let vel = [
                            ((b.pos_mm[0] - p_mm[0]) as f64 / 450.0) as f32,
                            0.65,
                            ((b.pos_mm[2] - p_mm[2]) as f64 / 450.0) as f32,
                        ];
                        out.push(FxEvent::FishingTrail { at: p, vel });
                    }
                }
                BobberState::Biting if prev != Some(BobberState::Biting) => {
                    out.push(FxEvent::FishingBite { at });
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bobber_view_tracks_biting_plunge_and_transitions_emit_fx() {
        let mut game = crate::remote::tests::remote();
        let pos = ChunkPos::new(0, 0, 0);
        let base = BobberView {
            id: 1,
            owner: 7,
            pos_mm: [5_500, 62_900, 5_500],
            vel_mm_s: [0; 3],
            state: BobberState::Flying,
            bite_at_ms: 10_000,
            trail_seed: 42,
            open_water: true,
        };
        game.set_remote_bobbers(pos, vec![base]);
        assert_eq!(game.bobbers().len(), 1);
        let mut ev = Vec::new();
        game.collect_fishing_fx(&mut ev);
        assert!(ev.is_empty());

        game.set_remote_bobbers(
            pos,
            vec![BobberView {
                state: BobberState::Trail,
                ..base
            }],
        );
        game.collect_fishing_fx(&mut ev);
        assert!(ev
            .iter()
            .any(|e| matches!(e, FxEvent::FishingSplash { .. })));
        assert!(ev.iter().any(|e| matches!(e, FxEvent::FishingTrail { .. })));

        ev.clear();
        game.set_remote_bobbers(
            pos,
            vec![BobberView {
                state: BobberState::Biting,
                ..base
            }],
        );
        game.collect_fishing_fx(&mut ev);
        assert!(ev.iter().any(|e| matches!(e, FxEvent::FishingBite { .. })));

        let floating_y = BobberView {
            state: BobberState::Floating,
            ..base
        }
        .render_pos(10_200)[1];
        let biting_y = BobberView {
            state: BobberState::Biting,
            ..base
        }
        .render_pos(10_200)[1];
        assert!(biting_y < floating_y - 0.1);
    }
}
