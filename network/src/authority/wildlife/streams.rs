//! 只维护当前驻留与分区历史。视野订阅基线和分页不反向改变台账。
use super::{pages, wire::*};
use crate::sync::{
    delta_to_wire, PartEvent, PartHistory, PartOp, PartRead, PartSnapshotStore, PartVersion,
};
use mw_runtime::{ActorBook, ActorDelta};
use mw_session::PlayerId;
use mw_world::ChunkPos;
use std::{collections::BTreeMap, time::Instant};

type Key = (PlayerId, ChunkPos);
pub(super) struct Streams {
    history: PartHistory,
    // actor -> (驻留区块，驻留号，最近一次发布)
    residents: BTreeMap<u64, (ChunkPos, u64, u64)>,
    // 本次授权后第一次读到的版本。即使客户端伪造旧基线，也不能读到失权期间的历史。
    floors: BTreeMap<Key, (u64, u64, u64)>,
    pages: PartSnapshotStore,
    start: Instant,
}
impl Streams {
    pub(super) fn new(limits: super::WildlifeLimits) -> Self {
        Self {
            history: PartHistory::new(limits.history),
            residents: BTreeMap::new(),
            floors: BTreeMap::new(),
            pages: PartSnapshotStore::new(limits.snapshots),
            start: Instant::now(),
        }
    }
}

impl Streams {
    pub(super) fn publish(&mut self, book: &ActorBook, changes: &[ActorDelta]) {
        let mut ops = Vec::with_capacity(changes.len());
        let seq = self.history.next_seq();
        for change in changes {
            let id = match change {
                ActorDelta::Spawned(a) => a.id,
                ActorDelta::Moved { id, .. } | ActorDelta::Removed { id } => *id,
            };
            let current = book.get(id);
            if let Some((old, res, _)) = self.residents.remove(&id) {
                if current.is_some_and(|a| chunk(a.pose.pos_mm) == old) {
                    self.residents.insert(id, (old, res, seq));
                    ops.push(PartOp::Move {
                        chunk: old,
                        res,
                        delta: delta_to_wire(change),
                    });
                    continue;
                }
                ops.push(PartOp::Remove {
                    chunk: old,
                    res,
                    id,
                });
            }
            if let Some(a) = current {
                let pos = chunk(a.pose.pos_mm);
                self.residents.insert(id, (pos, seq, seq));
                ops.push(PartOp::Spawn {
                    chunk: pos,
                    delta: delta_to_wire(&ActorDelta::Spawned(*a)),
                });
            }
        }
        self.history.publish(&ops);
    }
    pub(super) fn unload(&mut self, pos: ChunkPos) {
        self.history.unload(pos);
        self.floors.retain(|(_, p), _| *p != pos);
        self.pages.drop_chunk(pos);
    }
    pub(super) fn expire(&mut self) {
        self.pages.expire(self.start.elapsed().as_millis() as u64);
    }

    pub(super) fn read(
        &mut self,
        book: &ActorBook,
        key: Key,
        allowed: Option<u64>,
        have: Cursor,
        budget: usize,
    ) -> Part {
        let (player, pos) = key;
        let (epoch, rev) = self.history.head(pos).unwrap_or_default();
        let mut cursor = Cursor {
            sub: allowed.unwrap_or(have.sub),
            epoch,
            rev,
            ..Default::default()
        };
        let status = |status| Part {
            pos,
            cursor: Cursor {
                sub: have.sub,
                ..Default::default()
            },
            status,
            events: Vec::new(),
        };
        let Some(sub) = allowed else {
            self.floors.remove(&key);
            self.pages.drop_player_chunk(player, pos);
            return status(DENIED);
        };
        if have.sub != 0 && have.sub != sub {
            if self.floors.get(&key).is_some_and(|floor| floor.0 != sub) {
                self.pages.drop_player_chunk(player, pos);
            }
            return status(DENIED);
        }
        let floor = self.floors.entry(key).or_insert((sub, epoch, rev));
        if (floor.0, floor.1) != (sub, epoch) {
            *floor = (sub, epoch, rev);
            self.pages.drop_player_chunk(player, pos);
        }
        let limit = PAGE.min(budget.saturating_sub(64) / EVENT_COST);
        let now = self.start.elapsed().as_millis() as u64;
        if have.token != 0 {
            if limit == 0 {
                return status(DEFERRED);
            }
            return pages::read_page(&mut self.pages, player, pos, have, limit, now);
        }
        if have.sub == sub && have.epoch == epoch && have.rev >= floor.2 {
            if have.rev == rev {
                return Part {
                    pos,
                    cursor,
                    status: CURRENT,
                    events: vec![],
                };
            }
            if let PartRead::Frames(frames) = self.history.read(pos, epoch, have.rev) {
                if frames.iter().map(|f| f.events.len()).sum::<usize>() <= limit {
                    return Part {
                        pos,
                        cursor,
                        status: DELTA,
                        events: frames
                            .into_iter()
                            .flat_map(|f| f.events.iter().copied())
                            .collect(),
                    };
                }
            }
        }
        if limit == 0 {
            return status(DEFERRED);
        }
        let records = book.in_chunk(runtime_chunk(pos));
        let events: Vec<_> = records
            .into_iter()
            .map(|a| {
                let (_, res, seq) = self.residents[&a.id];
                PartEvent {
                    seq,
                    res,
                    chunk: pos,
                    delta: delta_to_wire(&ActorDelta::Spawned(*a)),
                }
            })
            .collect();
        if events.len() <= limit {
            return Part {
                pos,
                cursor,
                status: SNAPSHOT,
                events,
            };
        }
        let version = PartVersion {
            stream_epoch: epoch,
            rev,
        };
        let records = events.iter().map(pages::tracked).collect();
        let Ok(token) = self.pages.begin(player, pos, sub, version, records, now) else {
            return status(DEFERRED);
        };
        cursor.token = token.0;
        pages::read_page(&mut self.pages, player, pos, cursor, limit, now)
    }
}
pub(super) fn runtime_chunk(pos: ChunkPos) -> mw_runtime::ChunkPos {
    mw_runtime::ChunkPos {
        x: pos.x,
        y: pos.y,
        z: pos.z,
    }
}
