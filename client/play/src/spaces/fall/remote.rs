//! 联机附着空间重力方块远端插值状态：接收 `MWU1` 快照并在客户端帧率下平滑推进。

use mw_fleet::SpaceFallView;
use mw_space_fall::{BodyCell, FallingBody};
use mw_space_store::SpaceKey;
use mw_world::{BlockRegistry, Registry, AIR};
use std::collections::{BTreeMap, BTreeSet};

/// 超过该位移误差时直接对齐权威位置，避免传送或绕圈跳变产生拉丝。
const SNAP_DIST_SQ: f64 = 16.0;
/// 两次快照间允许向前外推的最大时长（秒），避免弱网丢包时穿过甲板。
const MAX_EXTRAPOLATE_S: f64 = 0.12;
/// 指数平滑收敛速率（1/秒）。
const BLEND_RATE: f64 = 18.0;

struct TrackedFall {
    id: u64,
    host: SpaceKey,
    pos: [f64; 3],
    target_pos: [f64; 3],
    vel: [f64; 3],
    cells: Vec<BodyCell>,
    age_s: f64,
}

impl TrackedFall {
    fn to_body(&self) -> FallingBody {
        FallingBody {
            id: self.id,
            host: self.host,
            pos: self.pos,
            vel: self.vel,
            cells: self.cells.clone(),
            rest_steps: 0,
            last_normal: None,
        }
    }
}

/// 联机客户端收到的附着空间重力下落体插值表。
#[derive(Default)]
pub(super) struct RemoteFall {
    bodies: BTreeMap<u64, TrackedFall>,
}

impl RemoteFall {
    /// 吸收最新一帧权威快照并平滑衔接；本帧缺失的编号移除（由 `FallPainter` 保留 2 帧防闪烁）。
    pub(super) fn apply(&mut self, views: &[SpaceFallView], registry: &Registry) {
        let mut seen = BTreeSet::new();
        for view in views {
            let cells: Vec<BodyCell> = view
                .cells
                .iter()
                .filter_map(|&(offset, ref name)| {
                    let block = registry.lookup(name)?;
                    (block != AIR).then_some(BodyCell { offset, block })
                })
                .collect();
            if cells.is_empty() {
                continue;
            }
            seen.insert(view.id);
            let host = SpaceKey(view.host);
            match self.bodies.get_mut(&view.id) {
                Some(entry) if entry.host == host => {
                    let err_sq: f64 = (0..3).map(|i| (view.pos[i] - entry.pos[i]).powi(2)).sum();
                    if err_sq > SNAP_DIST_SQ {
                        entry.pos = view.pos;
                    }
                    entry.target_pos = view.pos;
                    entry.vel = view.vel;
                    entry.cells = cells;
                    entry.age_s = 0.0;
                }
                _ => {
                    self.bodies.insert(
                        view.id,
                        TrackedFall {
                            id: view.id,
                            host,
                            pos: view.pos,
                            target_pos: view.pos,
                            vel: view.vel,
                            cells,
                            age_s: 0.0,
                        },
                    );
                }
            }
        }
        self.bodies.retain(|id, _| seen.contains(id));
    }

    /// 按客户端帧步长 `dt` 平滑推进全部远端下落体位置。
    pub(super) fn follow(&mut self, dt: f32) {
        let dt = f64::from(dt).clamp(0.0, 0.1);
        if dt <= 0.0 || self.bodies.is_empty() {
            return;
        }
        let alpha = 1.0 - (-dt * BLEND_RATE).exp();
        for body in self.bodies.values_mut() {
            let step = (MAX_EXTRAPOLATE_S - body.age_s).clamp(0.0, dt);
            body.age_s += dt;
            for i in 0..3 {
                body.target_pos[i] += body.vel[i] * step;
                body.pos[i] += (body.target_pos[i] - body.pos[i]) * alpha;
            }
        }
    }

    /// 断线、换维或重入场时清空全部远端下落体缓存。
    pub(super) fn clear(&mut self) {
        self.bodies.clear();
    }

    pub(super) fn len(&self) -> usize {
        self.bodies.len()
    }

    pub(super) fn bodies(&self) -> Vec<FallingBody> {
        self.bodies.values().map(TrackedFall::to_body).collect()
    }

    pub(super) fn bodies_in(&self, host: SpaceKey) -> Vec<FallingBody> {
        self.bodies
            .values()
            .filter(|b| b.host == host)
            .map(TrackedFall::to_body)
            .collect()
    }
}
