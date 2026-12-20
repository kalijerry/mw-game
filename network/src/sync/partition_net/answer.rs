//! 服务端对单个区块请求项的回答：鉴权、快照分页、增量帧或新建快照。

use super::codec::{ENTITY_BYTES, MAX_EVENT_BYTES};
use super::msg::*;
use super::service::{PartitionService, State, RECORD_MIN};
use crate::sync::partition::{Access, PageResult, SnapshotId, Tracked, Version};
use crate::sync::PartEvent;
use mw_session::PlayerId;
use mw_world::ChunkPos;

impl PartitionService {
    pub(super) fn one(
        &self,
        st: &mut State,
        player: PlayerId,
        item: &Item,
        room: usize,
        first: bool,
        now: u64,
    ) -> ChunkReply {
        let chunk = item.chunk;
        let reply = |status, payload| ChunkReply {
            chunk,
            status,
            payload,
        };
        let sub = match st.subs.authorize(player, chunk, item.sub_epoch) {
            Access::Granted(e) => e,
            Access::NoAccess => {
                st.store.drop_player_chunk(player, chunk);
                return reply(Status::NoAccess, None);
            }
        };
        if item.snapshot != 0 {
            let max = self.page_limit(room);
            return match st.store.page(
                SnapshotId(item.snapshot),
                player,
                chunk,
                sub,
                item.offset as usize,
                max,
                now,
            ) {
                PageResult::Page {
                    entities,
                    next,
                    version,
                } => snapshot_reply(
                    chunk,
                    sub,
                    version,
                    item.snapshot,
                    item.offset,
                    next,
                    entities,
                ),
                PageResult::Restart => reply(Status::Complete, Some(Payload::Restart)),
                PageResult::NoAccess => reply(Status::NoAccess, None),
            };
        }
        if item.stream_epoch == 0 {
            return self.begin(st, player, chunk, sub, room, now);
        }
        match st.history.read(chunk, item.stream_epoch, item.rev) {
            crate::sync::PartRead::Current => reply(
                Status::Complete,
                Some(Payload::Current {
                    sub_epoch: sub,
                    stream_epoch: item.stream_epoch,
                    rev: item.rev,
                }),
            ),
            crate::sync::PartRead::NeedSnapshot => self.begin(st, player, chunk, sub, room, now),
            crate::sync::PartRead::Frames(frames) => {
                let mut taken: Vec<(u64, Vec<PartEvent>)> = Vec::new();
                let mut used = RECORD_MIN + 1 + 16 + 2;
                let mut all = true;
                for f in frames {
                    let cost = 12 + f.events.len() * MAX_EVENT_BYTES;
                    if used + cost > room {
                        all = false;
                        break;
                    }
                    used += cost;
                    taken.push((f.rev, f.events.clone()));
                }
                if taken.is_empty() {
                    // 一帧也放不下：整条回复的第一个区块仍放不下说明这帧永远发不出去，改发快照。
                    return if first {
                        self.begin(st, player, chunk, sub, room, now)
                    } else {
                        reply(Status::Deferred, None)
                    };
                }
                let status = if all {
                    Status::Complete
                } else {
                    Status::Partial
                };
                reply(
                    status,
                    Some(Payload::Frames {
                        sub_epoch: sub,
                        stream_epoch: item.stream_epoch,
                        frames: taken,
                    }),
                )
            }
        }
    }

    fn page_limit(&self, room: usize) -> usize {
        let fit = room.saturating_sub(RECORD_MIN + 1 + 32 + 12) / ENTITY_BYTES;
        fit.min(self.cfg.page_entities)
    }

    /// 为区块暂存一份固定版本快照并返回第一页。预算不足时 `Deferred`。
    fn begin(
        &self,
        st: &mut State,
        player: PlayerId,
        chunk: ChunkPos,
        sub: u64,
        room: usize,
        now: u64,
    ) -> ChunkReply {
        let max = self.page_limit(room);
        if max == 0 {
            return ChunkReply {
                chunk,
                status: Status::Deferred,
                payload: None,
            };
        }
        let (stream_epoch, rev) = st.history.ensure_stream(chunk);
        let entities: Vec<(u64, Tracked)> = st
            .live
            .get(&chunk)
            .map(|m| m.iter().map(|(k, v)| (*k, *v)).collect())
            .unwrap_or_default();
        let version = Version { stream_epoch, rev };
        let Ok(id) = st.store.begin(player, chunk, sub, version, entities, now) else {
            return ChunkReply {
                chunk,
                status: Status::Deferred,
                payload: None,
            };
        };
        match st.store.page(id, player, chunk, sub, 0, max, now) {
            PageResult::Page {
                entities,
                next,
                version,
            } => snapshot_reply(chunk, sub, version, id.0, 0, next, entities),
            _ => ChunkReply {
                chunk,
                status: Status::Deferred,
                payload: None,
            },
        }
    }
}

fn snapshot_reply(
    chunk: ChunkPos,
    sub: u64,
    version: Version,
    snapshot: u64,
    offset: u32,
    next: Option<usize>,
    entities: Vec<SnapEntity>,
) -> ChunkReply {
    ChunkReply {
        chunk,
        status: if next.is_some() {
            Status::Partial
        } else {
            Status::Complete
        },
        payload: Some(Payload::Snapshot {
            sub_epoch: sub,
            stream_epoch: version.stream_epoch,
            rev: version.rev,
            snapshot,
            offset,
            next: next.map_or(NO_NEXT, |n| n as u32),
            entities,
        }),
    }
}
