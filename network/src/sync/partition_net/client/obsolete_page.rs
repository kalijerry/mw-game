//! 从 `client` 拆出：`obsolete_page`、`payload`。

use super::*;

impl PartClient {
    // 已推进的游标不能被并发的重复首页重置。Restart 只作废对应的游标。
    pub(super) fn obsolete_page(
        &self,
        item: &Item,
        payload: &Payload,
        older_request: bool,
    ) -> bool {
        let pending = self.pending.get(&item.chunk);
        match payload {
            Payload::Restart => pending.is_none_or(|p| p.key.snapshot != item.snapshot),
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                offset: 0,
                next,
                ..
            } if older_request && *next != NO_NEXT => pending.is_some_and(|p| {
                p.key.sub_epoch == *sub_epoch && p.key.stream_epoch == *stream_epoch
            }),
            _ => false,
        }
    }

    /// 应用一个区块的负载，返回是否顺利（不顺利时调用方应立即重新请求）。
    pub(super) fn payload(&mut self, chunk: ChunkPos, p: Payload) -> bool {
        match p {
            Payload::Revoked { .. } => unreachable!("handled before applying data"),
            Payload::Current {
                sub_epoch,
                stream_epoch,
                rev,
            } => self.mirror.synced(chunk).is_some_and(|s| {
                s.sub_epoch == sub_epoch && s.stream_epoch == stream_epoch && s.rev == rev
            }),
            Payload::Frames {
                sub_epoch,
                stream_epoch,
                frames,
            } => {
                for (rev, events) in &frames {
                    // 两次请求可能从同一修订出发，只接收此前没应用过的连续后缀。
                    if self.mirror.synced(chunk).is_some_and(|s| {
                        s.sub_epoch == sub_epoch && s.stream_epoch == stream_epoch && s.rev >= *rev
                    }) {
                        continue;
                    }
                    if !self
                        .mirror
                        .apply_frame(chunk, sub_epoch, stream_epoch, *rev, events)
                    {
                        self.mirror.reset_sync(chunk);
                        return false;
                    }
                }
                true
            }
            Payload::Snapshot {
                sub_epoch,
                stream_epoch,
                rev,
                snapshot,
                offset,
                next,
                entities,
            } => {
                let key = SnapKey {
                    sub_epoch,
                    stream_epoch,
                    rev,
                    snapshot,
                };
                if offset == 0 && !self.mirror.begin_snapshot(chunk, key) {
                    return false;
                }
                if offset != 0 && self.pending.get(&chunk).map(|p| p.key) != Some(key) {
                    return false;
                }
                match self
                    .mirror
                    .stage_page(chunk, key, offset as usize, &entities)
                {
                    Stage::Ok => {}
                    Stage::Dropped | Stage::Gap => {
                        self.pending.remove(&chunk);
                        return false;
                    }
                }
                if next == NO_NEXT {
                    self.pending.remove(&chunk);
                    self.mirror.install_snapshot(chunk, key)
                } else {
                    let next = self
                        .pending
                        .get(&chunk)
                        .filter(|p| p.key == key)
                        .map_or(next, |p| p.next.max(next));
                    self.pending.insert(chunk, Pending { key, next });
                    true
                }
            }
            Payload::Restart => {
                self.mirror.abandon_snapshot(chunk);
                self.pending.remove(&chunk);
                false
            }
        }
    }
}
