//! 客户端远端掉落物的有界物理外推、地面钳制、指数收敛、随舱投影与动画时钟。
//!
//! 权威位姿保留在 `RemoteLife::drop_meta` 供拾取距离核对；本模块仅维护渲染/表现用的平滑状态，
//! 并支持接收轻量掉落物同步帧（`MWD2` 语义）同时兼容滞后 `ChunkUpdated` 防回弹。

mod step;
mod tracker;
mod types;

use crate::game::VoxelGame;
use mw_mod_drops::ItemDrop;
use mw_scene::voxel::drops::{drop_flags, DropVisualEvent};
use mw_world::ChunkPos;
use std::collections::{BTreeMap, BTreeSet};
use step::{apply_feed_item, step_track};
use tracker::collect_evictions;
pub use types::*;

/// 单次权威快照后允许继续物理外推的最大时长（秒）。
pub(crate) const MAX_EXTRAPOLATE_S: f32 = 0.12;
/// 位置误差平方超过该阈值（4 格）时直接对齐权威位置。
pub(crate) const SNAP_DIST_SQ: f64 = 16.0;
/// 指数平滑收敛速率（1/秒）。
const SMOOTH_RATE: f64 = 22.0;
/// 休眠态误差平方小于该值时直接贴合目标，避免亚像素抖动。
const SLEEP_RESIDUAL_SQ: f64 = 1e-8;
/// 权威存活时长与本地时钟偏差超过该阈值（秒）时强制纠偏。
const AGE_SNAP_S: f32 = 0.25;
/// 自由下落终端速率上界（格/秒，与 `mw_drops::DropEnv::base_overworld` 对齐）。
const TERMINAL_FALL_SPEED: f64 = 30.0;
/// 场景层共享的 5 位运动标志掩码（丢弃协议高位与保留位）。
const DROP_FLAGS_MASK: u8 = drop_flags::ON_GROUND
    | drop_flags::IN_FLUID
    | drop_flags::BOUNCED
    | drop_flags::SLEEPING
    | drop_flags::MERGED;

/// 单个远端掉落物的本地平滑与动画状态。
#[derive(Clone, Debug)]
pub(crate) struct DropTrack {
    pub(crate) id: u64,
    pub(crate) chunk: ChunkPos,
    pub(crate) version: u64,
    pub(crate) time_ms: u64,
    pub(crate) dim: String,
    pub(crate) space_id: Option<u32>,
    pub(crate) frame: String,
    pub(crate) auth_pos: [f64; 3],
    pub(crate) auth_vel: [f32; 3],
    pub(crate) shown_pos: [f64; 3],
    pub(crate) world_pos: [f64; 3],
    pub(crate) extrap_pos: [f64; 3],
    pub(crate) extrap_vel: [f32; 3],
    pub(crate) since_snap: f32,
    pub(crate) age: f32,
    pub(crate) delay: f32,
    pub(crate) flags: u8,
    pub(crate) bounce_pulse: bool,
    pub(crate) merge_pulse: bool,
    pub(crate) impact_speed: f32,
    pub(crate) item: u32,
    pub(crate) count: u32,
}

impl DropTrack {
    pub(crate) fn as_item_drop(&self) -> ItemDrop {
        ItemDrop {
            id: self.id,
            pos: self.world_pos,
            vel: self.extrap_vel,
            item: self.item,
            count: self.count,
            age: self.age,
            delay: self.delay,
        }
    }
}

/// 按 `drop.id` 维护远端掉落物平滑外推、覆盖范围与待出队表现事件。
#[derive(Default)]
pub(crate) struct DropTracker {
    pub(crate) tracks: BTreeMap<u64, DropTrack>,
    pub(crate) coverage: Option<DropCoverage>,
    pub(crate) viewer_id: u64,
    pub(crate) pending_events: Vec<DropVisualEvent>,
}

impl VoxelGame {
    /// 设置本机玩家编号，供拾取视觉事件判定 `is_local_collector`。
    pub fn set_drop_viewer_id(&mut self, viewer_id: u64) {
        if let Some(life) = &mut self.remote_life {
            life.drop_tracker.viewer_id = viewer_id;
        }
    }

    /// 显式切换轻量掉落物同步通道接管态与覆盖半径。
    pub fn set_drop_feed_active(&mut self, active: bool, coverage: Option<DropCoverage>) {
        if let Some(life) = &mut self.remote_life {
            life.drop_feed_active = active;
            life.drop_tracker.coverage = coverage;
        }
    }

    /// 应用一帧轻量掉落物同步数据（全量或增量），启用防滞后区块覆写保护并排队视觉事件。
    pub fn apply_remote_drop_feed(&mut self, frame: DropFeedFrame) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        state.drop_feed_active = true;
        if let Some(cov) = frame.coverage {
            state.drop_tracker.coverage = Some(cov);
        }
        let items = &self.dim.simulation.state().base.items;
        let mut seen = BTreeSet::new();
        for item in frame.upserts {
            if let Some(id) = apply_feed_item(state, items, frame.version, item) {
                seen.insert(id);
            }
        }
        let mut pending = Vec::with_capacity(frame.events.len());
        for &ev in &frame.events {
            match ev {
                DropFeedEvent::Collected {
                    id, item_id, count, ..
                } => {
                    let track = state.drop_tracker.tracks.get(&id);
                    let item = if item_id == u32::MAX {
                        track.map_or(u32::MAX, |t| t.item)
                    } else {
                        item_id
                    };
                    let qty = if count == 0 {
                        track.map_or(1, |t| t.count)
                    } else {
                        count
                    };
                    pending.push((ev, item, qty));
                }
                DropFeedEvent::Merged { .. } => pending.push((ev, u32::MAX, 0)),
            }
        }
        let drop_ids = collect_evictions(
            state,
            frame.full,
            frame.version,
            frame.coverage,
            &frame.removed,
            &seen,
        );
        for id in drop_ids {
            state
                .drop_high_water
                .entry(id)
                .and_modify(|v| *v = (*v).max(frame.version))
                .or_insert(frame.version);
            state.drops.remove(&id);
            state.drop_meta.remove(&id);
            state.drop_tracker.tracks.remove(&id);
        }
        let mut built = Vec::with_capacity(pending.len());
        for (ev, item_id, count) in pending {
            match ev {
                DropFeedEvent::Collected {
                    id,
                    collector_id,
                    from_pos,
                    ..
                } => {
                    let Some(shape) = self.drop_shape(item_id, true) else {
                        continue;
                    };
                    let (block_light, sky_light) = self.drop_light(from_pos);
                    built.push(DropVisualEvent::Collected {
                        id,
                        collector_id,
                        is_local_collector: false,
                        from_pos,
                        shape,
                        copies: mw_scene::voxel::drops::copies_for(count),
                        item_id,
                        block_light,
                        sky_light,
                    });
                }
                DropFeedEvent::Merged {
                    survivor_id,
                    absorbed_id,
                    pos,
                } => built.push(DropVisualEvent::Merged {
                    survivor_id,
                    absorbed_id,
                    pos,
                }),
            }
        }
        if let Some(state) = &mut self.remote_life {
            state.drop_tracker.pending_events.extend(built);
        }
    }

    /// 步进远端掉落物的有界物理外推、地面钳制、指数收敛、随舱投影与动画时钟。
    pub(crate) fn step_remote_drops(&mut self, dt: f32) {
        if self.remote_life.is_none() {
            return;
        }
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let g_vec = self.voxel_physics_gravity();
        let frozen = self.time_frozen();
        let mut aboard = Vec::new();
        {
            let world = self.dim.streamer.world();
            let registry = self.registry.as_ref();
            let life = self.remote_life.as_mut().expect("上面刚确认存在");
            life.drop_tracker
                .tracks
                .retain(|id, _| life.drops.contains_key(id));
            for track in life.drop_tracker.tracks.values_mut() {
                step_track(track, dt, g_vec, frozen, world, registry);
                if let Some(space) = track.space_id {
                    aboard.push((track.id, space, track.shown_pos.map(|v| v as f32)));
                }
            }
        }
        let projected: Vec<_> = aboard
            .into_iter()
            .filter_map(|(id, space, local)| Some((id, self.deck_point(space, local)?)))
            .collect();
        let life = self.remote_life.as_mut().expect("上面刚确认存在");
        for (id, world_pt) in projected {
            if let Some(track) = life.drop_tracker.tracks.get_mut(&id) {
                track.world_pos = world_pt.to_array();
            }
        }
        for (&id, track) in &life.drop_tracker.tracks {
            if let Some((_, _, drop)) = life.drops.get_mut(&id) {
                drop.pos = track.world_pos;
                drop.vel = track.extrap_vel;
                drop.age = track.age;
                drop.delay = track.delay;
            }
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_feed;
