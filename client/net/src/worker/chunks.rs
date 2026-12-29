//! 区块拉取的冷却分类与在途快照防误撤权。排队和由近到远在后台下载任务里（`fetcher`）。

use super::{Worker, CHUNK_COOLDOWN};
use crate::SessionEvent;
use mw_network::sync::View;
use mw_network::RequestError;
use mw_world::{coord, ChunkPos, Coord};
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

/// 区块拉取失败的冷却原因，用于区分可随玩家移动立即解除的拒绝冷却。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CooldownKind {
    Busy,
    Rejected,
    Unreadable,
    Other,
}

pub(super) fn feet_chunk(feet: [f64; 3]) -> ChunkPos {
    let [x, y, z] = feet.map(|f| (f.floor() as Coord).div_euclid(coord(mw_world::CHUNK_SIZE)));
    ChunkPos::new(x, y, z)
}

impl Worker {
    pub(super) fn update_server_chunk_center(&mut self, feet: [f64; 3]) {
        if !feet.iter().all(|f| f.is_finite()) {
            return;
        }
        let next = feet_chunk(feet);
        if self.server_chunk_center != Some(next) {
            self.server_chunk_center = Some(next);
            self.chunk_diag.set_center(next);
            self.clear_rejected_cooldowns();
            if let Some(fetcher) = &self.fetcher {
                let _ = fetcher.ask.send(super::fetcher::Ask::ServerCenter(next));
            }
        }
    }

    fn clear_rejected_cooldowns(&mut self) {
        self.cooldowns
            .retain(|_, (_, kind)| *kind != CooldownKind::Rejected);
    }

    pub(super) fn is_cooled_down(&self, pos: ChunkPos, now: Instant) -> bool {
        self.cooldowns
            .get(&pos)
            .is_some_and(|&(until, _)| now < until)
    }

    pub(super) fn record_chunk_cooldown(&mut self, pos: ChunkPos, code: Option<RequestError>) {
        let (delay, kind) = match code {
            Some(RequestError::Busy | RequestError::Timeout) => {
                (Duration::from_millis(250), CooldownKind::Busy)
            }
            Some(RequestError::TerrainUnreadable) => {
                (Duration::from_secs(30), CooldownKind::Unreadable)
            }
            _ => (CHUNK_COOLDOWN, CooldownKind::Rejected),
        };
        self.cooldowns.insert(pos, (Instant::now() + delay, kind));
    }

    pub(super) fn emit_chunk_updated(&mut self, pos: ChunkPos, view: &View) {
        let scene = view.scene();
        self.source.set_water_tones(pos, scene.tones);
        self.source.insert_cached(pos, &scene.chunk);
        self.chunk_update_seq = self.chunk_update_seq.wrapping_add(1);
        self.pending_installs.insert(pos, self.chunk_update_seq);
        let bobbers: Vec<crate::SceneBobber> = view
            .bobbers()
            .map(|(id, pos_mm, p)| crate::SceneBobber {
                id,
                owner: p.owner,
                pos_mm,
                vel_mm_s: p.vel_mm_s,
                state: p.state as u8,
                bite_at_ms: p.bite_at_ms,
                trail_seed: p.trail_seed,
                open_water: p.open_water,
            })
            .collect();
        self.emit(SessionEvent::ChunkUpdated {
            pos,
            revision: scene.revision,
            chunk: scene.chunk.clone(),
            drops: view.drops().collect(),
            spectacles: view.spectacles().collect(),
        });
        if !bobbers.is_empty() || self.bobber_chunks.remove(&pos) {
            if !bobbers.is_empty() {
                self.bobber_chunks.insert(pos);
            }
            self.emit(SessionEvent::Bobbers { pos, bobbers });
        }
    }

    pub(super) fn apply_loaded_chunks(&mut self, chunks: Vec<ChunkPos>, ack_seq: u64) {
        self.pending_installs.retain(|_, seq| *seq > ack_seq);
        let mut next: BTreeSet<ChunkPos> = chunks.into_iter().collect();
        // 尚未被主线程 poll_events() 消费的 ChunkUpdated 仍视为在途已加载，
        // 避免滞后的 SetLoadedChunks 快照把刚发出的区块误撤权。
        for &pos in self.pending_installs.keys() {
            next.insert(pos);
        }
        let old = std::mem::replace(&mut self.loaded, next);
        let removed: Vec<_> = old.difference(&self.loaded).copied().collect();
        self.invalidate_scenes(&removed);
    }
}
