//! 托管线集的休眠空线表：来源全局计数未变时整体跳过，变动时在同调用内按编号升序级联唤醒下游线。
use super::{Idle, Sleepers};
use crate::client::ItemLink;
use mw_power::PowerClient;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

impl Sleepers {
    /// 把托管线集里的休眠空线全部放回待处理队列。
    pub(crate) fn wake_resting(&mut self) {
        if self.resting.is_empty() {
            return;
        }
        self.ready.append(&mut self.resting);
        self.ready.sort_unstable();
        self.epoch_valid = false;
    }

    /// 全局补货计数变化时，把已补货或失效的休眠空线放回 `ready`。
    pub(super) fn poll_resting(&mut self, lines: &[ItemLink], start_epoch: u64) {
        if self.resting.is_empty() || (self.epoch_valid && start_epoch == self.epoch) {
            return;
        }
        let prev = self.ready.len();
        let (ready, idle) = (&mut self.ready, &self.idle);
        self.resting.retain(|&i| {
            if idle[i].rests(&lines[i], false) {
                return true;
            }
            ready.push(i);
            false
        });
        if self.ready.len() > prev {
            self.sort_ready(prev);
        }
    }

    /// 刚访问的线 `after` 改变了全局补货计数时，扫描 `resting` 唤醒所有编号大于 `after`
    /// 且不再休眠的下游线，覆盖转发与包装式 `ItemStore`（不依赖外层 `Arc` 地址）。
    /// 返回仍在休眠的下游线的最大编号，没有下游线时返回 `after`。
    pub(super) fn cascade_after(
        &mut self,
        lines: &[ItemLink],
        after: usize,
        cascade: &mut BinaryHeap<Reverse<usize>>,
    ) -> usize {
        let mut upper_bound = after;
        let idle = &self.idle;
        self.resting.retain(|&j| {
            if j <= after {
                return true;
            }
            if idle[j].rests(&lines[j], false) {
                upper_bound = upper_bound.max(j);
                true
            } else {
                cascade.push(Reverse(j));
                false
            }
        });
        upper_bound
    }

    /// 已有前缀有序时，只在追加的尾部乱序时才重排。
    pub(super) fn sort_ready(&mut self, prev: usize) {
        if self.ready.len() <= prev {
            return;
        }
        let ordered = prev > 0
            && self.ready[prev - 1] < self.ready[prev]
            && self.ready[prev..].windows(2).all(|w| w[0] < w[1]);
        if !ordered {
            self.ready.sort_unstable();
        }
    }

    /// 判断刚刚访问过的线是否可以放进休眠表。
    pub(super) fn can_park(idle: &Idle, link: &ItemLink) -> bool {
        idle.empty && idle.supply.is_some() && idle.knows(link) && link.pump.is_none()
    }

    pub(super) fn save_epoch(&mut self, start_epoch: u64) {
        if crate::supply::epoch() == start_epoch {
            self.epoch = start_epoch;
            self.epoch_valid = true;
        } else {
            self.epoch_valid = false;
        }
    }

    pub(crate) fn advance_managed(&mut self, lines: &mut [ItemLink], now: u64, managed: bool) {
        self.advance_with_managed(lines, now, managed, |link| link.deliver(now));
    }

    /// 按编号升序推进 `ready` 与同调用内级联唤醒的下游线。
    pub(super) fn drain_ready(
        &mut self,
        lines: &mut [ItemLink],
        managed: bool,
        start_epoch: u64,
        mut visit_one: impl FnMut(&mut ItemLink, &mut Idle, &mut bool) -> bool,
        skip_count: &mut bool,
    ) {
        let mut ready = std::mem::take(&mut self.scratch);
        ready.clear();
        std::mem::swap(&mut self.ready, &mut ready);
        let mut cursor = 0usize;
        let mut cascade = BinaryHeap::<Reverse<usize>>::new();
        // 新加入休眠表的线已按编号访问，只有入口已有的休眠线可能在访问位置之后。
        let mut resting_upper_bound = if self.resting.is_empty() {
            0
        } else {
            lines.len().saturating_sub(1)
        };
        while cursor < ready.len() || !cascade.is_empty() {
            let i = match (ready.get(cursor).copied(), cascade.peek().copied()) {
                (Some(r), Some(Reverse(c))) if c < r => {
                    cascade.pop();
                    c
                }
                (Some(r), Some(Reverse(c))) if c == r => {
                    cascade.pop();
                    cursor += 1;
                    r
                }
                (Some(r), _) => {
                    cursor += 1;
                    r
                }
                (None, Some(Reverse(c))) => {
                    cascade.pop();
                    c
                }
                (None, None) => break,
            };
            let can_cascade = managed && i < resting_upper_bound;
            let ep_before = if can_cascade {
                crate::supply::epoch()
            } else {
                start_epoch
            };
            let link = &mut lines[i];
            let visited = visit_one(link, &mut self.idle[i], skip_count);
            if managed && Self::can_park(&self.idle[i], link) {
                self.resting.push(i);
            } else if !visited || link.pump.is_some() || !link.line.advance_in_flight(0, false) {
                self.ready.push(i);
            } else if let Some(t) = link.line.next_event_ms() {
                self.due.entry(t).or_default().push(i);
            } else {
                self.ready.push(i);
            }
            if visited && can_cascade && crate::supply::epoch() != ep_before {
                resting_upper_bound = self.cascade_after(lines, i, &mut cascade);
            }
        }
        ready.clear();
        self.scratch = ready;
    }
}
