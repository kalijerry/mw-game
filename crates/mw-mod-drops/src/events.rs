//! 掉落物瞬态事件环：严格按游戏时间 `now_ms` 维护近期收集与合并事件。
//!
//! 滑动窗口（250 ms）与容量上限（每队列 64 条）只依赖游戏时刻，不调用墙钟，不写入存档字节，
//! 供同步层按 `seq > last_seen_seq` 幂等消费。

use crate::DropCollected;
use mw_drops::DropMerged;
use std::collections::VecDeque;

/// 瞬态事件保留的游戏时间窗口（毫秒）。
pub(crate) const WINDOW_MS: u64 = 250;
/// 单类瞬态事件队列的最大保留条数。
pub(crate) const MAX_EVENTS: usize = 64;

#[derive(Clone, Debug)]
struct TimedEvent<T> {
    at_ms: u64,
    seq: u64,
    event: T,
}

/// 掉落物瞬态收集与合并事件环（不落盘）。
#[derive(Clone, Debug, Default)]
pub(crate) struct DropEvents {
    event_seq: u64,
    recent_collected: VecDeque<TimedEvent<DropCollected>>,
    recent_merged: VecDeque<TimedEvent<DropMerged>>,
}

impl DropEvents {
    /// 当前最新事件序号（无事件时为 `0`）。
    pub(crate) fn seq(&self) -> u64 {
        self.event_seq
    }

    /// 写入一条收集事件，分配递增序号并按 `now_ms` 裁剪窗口与容量。
    pub(crate) fn push_collected(&mut self, now_ms: u64, event: DropCollected) {
        self.prune(now_ms);
        let seq = self.next_seq();
        push_bounded(&mut self.recent_collected, now_ms, seq, event);
    }

    /// 写入一条合并事件，分配递增序号并按 `now_ms` 裁剪窗口与容量。
    pub(crate) fn push_merged(&mut self, now_ms: u64, event: DropMerged) {
        self.prune(now_ms);
        let seq = self.next_seq();
        push_bounded(&mut self.recent_merged, now_ms, seq, event);
    }

    /// 按当前游戏时刻丢弃超出滑动窗口的过期事件。
    pub(crate) fn prune(&mut self, now_ms: u64) {
        prune_queue(&mut self.recent_collected, now_ms);
        prune_queue(&mut self.recent_merged, now_ms);
    }

    /// 返回 `now_ms` 窗口内仍有效的 `(seq, DropCollected)` 列表。
    pub(crate) fn recent_collected(&self, now_ms: u64) -> Vec<(u64, DropCollected)> {
        self.recent_collected
            .iter()
            .filter(|e| now_ms.saturating_sub(e.at_ms) <= WINDOW_MS)
            .map(|e| (e.seq, e.event))
            .collect()
    }

    /// 返回 `now_ms` 窗口内仍有效的 `(seq, DropMerged)` 列表。
    pub(crate) fn recent_merged(&self, now_ms: u64) -> Vec<(u64, DropMerged)> {
        self.recent_merged
            .iter()
            .filter(|e| now_ms.saturating_sub(e.at_ms) <= WINDOW_MS)
            .map(|e| (e.seq, e.event))
            .collect()
    }

    fn next_seq(&mut self) -> u64 {
        self.event_seq = self.event_seq.saturating_add(1);
        self.event_seq
    }
}

fn push_bounded<T>(queue: &mut VecDeque<TimedEvent<T>>, at_ms: u64, seq: u64, event: T) {
    queue.push_back(TimedEvent { at_ms, seq, event });
    while queue.len() > MAX_EVENTS {
        queue.pop_front();
    }
}

fn prune_queue<T>(queue: &mut VecDeque<TimedEvent<T>>, now_ms: u64) {
    while let Some(front) = queue.front() {
        if now_ms.saturating_sub(front.at_ms) > WINDOW_MS {
            queue.pop_front();
        } else {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn collected(id: u64) -> DropCollected {
        DropCollected {
            drop_id: id,
            collector_id: 7,
            from_pos: [1.0, 2.0, 3.0],
            item: 5,
            count: 2,
        }
    }

    fn merged(survivor_id: u64) -> DropMerged {
        DropMerged {
            survivor_id,
            absorbed_id: survivor_id + 100,
            pos: [2.0, 1.0, 2.0],
            item: 5,
            count: 3,
        }
    }

    #[test]
    fn sequence_is_monotonic_and_window_expires_by_game_time() {
        let mut ring = DropEvents::default();
        assert_eq!(ring.seq(), 0);
        ring.push_collected(100, collected(1));
        ring.push_merged(200, merged(2));
        assert_eq!(ring.seq(), 2);

        assert_eq!(ring.recent_collected(350).len(), 1);
        assert_eq!(ring.recent_collected(350)[0].0, 1);
        assert!(ring.recent_collected(351).is_empty());
        assert_eq!(ring.recent_merged(351).len(), 1);
        assert_eq!(ring.recent_merged(351)[0].0, 2);

        ring.prune(451);
        assert!(ring.recent_collected(451).is_empty());
        assert!(ring.recent_merged(451).is_empty());
    }

    #[test]
    fn ring_caps_each_queue_at_max_events() {
        let mut ring = DropEvents::default();
        for i in 0..(MAX_EVENTS as u64 + 10) {
            ring.push_collected(1000, collected(i));
            ring.push_merged(1000, merged(i));
        }
        let c = ring.recent_collected(1000);
        let m = ring.recent_merged(1000);
        assert_eq!(c.len(), MAX_EVENTS);
        assert_eq!(m.len(), MAX_EVENTS);
        assert_eq!(c[0].1.drop_id, 10);
        assert_eq!(m[0].1.survivor_id, 10);
        assert!(c.windows(2).all(|w| w[0].0 < w[1].0));
        assert!(m.windows(2).all(|w| w[0].0 < w[1].0));
    }
}
