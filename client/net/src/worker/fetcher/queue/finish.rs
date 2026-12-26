//! 从 `queue` 拆出：`finish`、`requeue_cooled`、`expire` 等。

use super::*;

impl Queue {
    /// 一个区块的结果回来了。返回结果是否还要。
    pub(in super::super) fn finish(
        &mut self,
        pos: ChunkPos,
        failed: Option<(Duration, CooldownKind)>,
        now: Instant,
    ) -> bool {
        let flight = self.flying.remove(&pos);
        let keep = flight.as_ref().is_some_and(Flight::keep);
        match failed {
            Some((wait, kind)) if keep => {
                let (is_new, urgent, unplaced) = match flight {
                    Some(Flight::New {
                        urgent, unplaced, ..
                    }) => (true, urgent, unplaced),
                    _ => (false, false, false),
                };
                // 发出之后服务端才认了落点，这次拒绝已经过时，马上再要。之后走动时照常冷却：
                // 服务端始终不给的区块若每走一步都重来，会占掉别的区块的批次。
                let stale =
                    unplaced && self.server_center.is_some() && kind == CooldownKind::Rejected;
                let wait = if stale { Duration::ZERO } else { wait };
                // 读不出的也要回流：主线程每个中心只要一次，人动不了就永远等不到第二次。
                let retry = is_new;
                self.cooling.insert(
                    pos,
                    Cooling {
                        until: now + wait,
                        kind,
                        retry,
                        urgent,
                    },
                );
            }
            None if keep => {
                self.recent.insert(pos, now + RECENT);
            }
            _ => {}
        }
        keep
    }

    pub(super) fn requeue_cooled(&mut self, pos: ChunkPos, entry: Cooling) {
        if !entry.retry || self.flying.contains_key(&pos) || self.recent.contains_key(&pos) {
            return;
        }
        if entry.urgent {
            if !self.urgent.contains(&pos) {
                self.urgent.push(pos);
            }
        } else if self.in_any_reach(pos) {
            self.wanted.insert(pos);
        } else {
            self.dropped.push(pos);
        }
    }

    /// 清理已过期的 `recent` 记录，并将冷却到期的可重试区块自动回流待取队列。
    pub(in super::super) fn expire(&mut self, now: Instant) {
        self.recent.retain(|_, t| *t > now);
        self.end_cooling(|c| c.until <= now);
    }

    /// 让这些区块不再冷却，还要重试的排回去。
    pub(super) fn end_cooling(&mut self, over: impl Fn(&Cooling) -> bool) {
        let cooling = self.cooling.iter().filter(|(_, c)| over(c));
        for pos in cooling.map(|(&p, _)| p).collect::<Vec<_>>() {
            if let Some(entry) = self.cooling.remove(&pos) {
                self.requeue_cooled(pos, entry);
            }
        }
    }

    pub(in super::super) fn handle(&mut self, ask: Ask) -> bool {
        match ask {
            Ask::Spawn { at, .. } => {
                self.online = true;
                self.center = Some(at);
                self.server_center = Some(at);
                self.cooling.clear();
            }
            Ask::ServerCenter(at) => {
                self.server_center = Some(at);
                self.end_cooling(|c| c.kind == CooldownKind::Rejected);
            }
            Ask::Refresh(pos, view) => {
                if !self.refresh.iter().any(|(p, _)| *p == pos) {
                    self.refresh.push_back((pos, view));
                }
            }
            Ask::Urgent(pos) => {
                self.cooling.remove(&pos);
                self.recent.remove(&pos);
                if !self.urgent.contains(&pos) {
                    self.urgent.push(pos);
                }
            }
            Ask::Forget(mut positions) => {
                // 两条有序队列各扫一遍，保留未撤销区块的相对顺序。
                positions.sort_unstable();
                self.urgent.retain(|p| positions.binary_search(p).is_err());
                self.refresh
                    .retain(|(p, _)| positions.binary_search(p).is_err());
                for pos in positions {
                    self.wanted.remove(&pos);
                    self.recent.remove(&pos);
                    self.cooling.remove(&pos);
                    if let Some(flight) = self.flying.get_mut(&pos) {
                        flight.discard();
                    }
                }
            }
            Ask::Clear => {
                *self = Queue::default();
                return true;
            }
            Ask::ReplaceClient(_) => {}
        }
        false
    }
}
