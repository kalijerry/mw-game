//! 客户端远端掉落物跟踪表的降级吸收、事件解析与过期条目回收。

use super::{DropCoverage, DropTrack, DropTracker, SNAP_DIST_SQ};
use crate::remote_drops::RemoteDrop;
use crate::remote_life::RemoteLife;
use mw_mod_drops::ItemDrop;
use mw_scene::voxel::drops::DropVisualEvent;
use mw_world::ChunkPos;
use std::collections::BTreeSet;

impl DropTracker {
    pub(crate) fn absorb_chunk_drop(
        &mut self,
        chunk_pos: ChunkPos,
        version: u64,
        item: u32,
        d: &RemoteDrop,
    ) -> ItemDrop {
        let world = d.pos_mm.map(|n| n as f64 / 1000.0);
        let auth = if d.space_id.is_some() {
            d.local_pos_mm.map(|n| n as f64 / 1000.0)
        } else {
            world
        };
        let track = match self.tracks.get_mut(&d.id) {
            Some(t) => {
                let same_frame = t.dim == d.dim && t.space_id == d.space_id && t.frame == d.frame;
                if !same_frame || super::step::dist_sq(t.shown_pos, auth) > SNAP_DIST_SQ {
                    t.shown_pos = auth;
                    t.world_pos = world;
                }
                t.chunk = chunk_pos;
                t.version = version;
                t.time_ms = d.time_ms;
                t.dim.clone_from(&d.dim);
                t.space_id = d.space_id;
                t.frame.clone_from(&d.frame);
                t.auth_pos = auth;
                t.auth_vel = [0.0; 3];
                t.extrap_pos = auth;
                t.extrap_vel = [0.0; 3];
                t.since_snap = 0.0;
                t.item = item;
                t.count = d.count;
                t
            }
            None => self.tracks.entry(d.id).or_insert_with(|| DropTrack {
                id: d.id,
                chunk: chunk_pos,
                version,
                time_ms: d.time_ms,
                dim: d.dim.clone(),
                space_id: d.space_id,
                frame: d.frame.clone(),
                auth_pos: auth,
                auth_vel: [0.0; 3],
                shown_pos: auth,
                world_pos: world,
                extrap_pos: auth,
                extrap_vel: [0.0; 3],
                since_snap: 0.0,
                age: 0.0,
                delay: 0.0,
                flags: 0,
                bounce_pulse: false,
                merge_pulse: false,
                impact_speed: 0.0,
                item,
                count: d.count,
            }),
        };
        track.as_item_drop()
    }

    pub(crate) fn drain_visual_events(&mut self) -> Vec<DropVisualEvent> {
        let viewer = self.viewer_id;
        self.pending_events
            .drain(..)
            .map(|ev| match ev {
                DropVisualEvent::Collected {
                    id,
                    collector_id,
                    from_pos,
                    shape,
                    copies,
                    item_id,
                    block_light,
                    sky_light,
                    ..
                } => DropVisualEvent::Collected {
                    id,
                    collector_id,
                    is_local_collector: collector_id != 0 && collector_id == viewer,
                    from_pos,
                    shape,
                    copies,
                    item_id,
                    block_light,
                    sky_light,
                },
                other => other,
            })
            .collect()
    }
}

pub(super) fn collect_evictions(
    state: &RemoteLife,
    full: bool,
    version: u64,
    coverage: Option<DropCoverage>,
    removed: &[u64],
    seen: &BTreeSet<u64>,
) -> Vec<u64> {
    let mut ids: Vec<u64> = removed
        .iter()
        .copied()
        .filter(|id| {
            state
                .drop_high_water
                .get(id)
                .is_none_or(|&hw| hw <= version)
        })
        .collect();
    if full {
        let cov = coverage.or(state.drop_tracker.coverage);
        ids.extend(
            state
                .drop_tracker
                .tracks
                .iter()
                .filter(|(id, t)| {
                    !seen.contains(id)
                        && t.version <= version
                        && cov.is_none_or(|c| c.contains_chunk(t.chunk))
                })
                .map(|(&id, _)| id),
        );
    }
    ids
}
