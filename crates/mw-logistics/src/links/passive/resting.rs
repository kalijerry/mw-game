//! 托管线集的休眠空线表：来源全局计数未变时整体跳过，并按源地址索引支持同调用内升序级联唤醒。
use super::{Idle, Sleepers};
use crate::client::ItemLink;
use mw_power::PowerClient;
use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::Arc;

#[inline]
pub(super) fn store_key<T: ?Sized>(arc: &Arc<T>) -> usize {
    Arc::as_ptr(arc) as *const () as usize
}

impl Sleepers {
    /// 把托管线集里的休眠空线全部放回待处理队列。
    pub(crate) fn wake_resting(&mut self) {
        if self.resting_count == 0 {
            return;
        }
        for (_, list) in std::mem::take(&mut self.resting_by_src) {
            self.ready.extend(list);
        }
        self.resting_count = 0;
        self.ready.sort_unstable();
        self.epoch_valid = false;
    }

    /// 全局补货计数变化时，把已补货或失效的休眠空线放回 `ready`。
    pub(super) fn poll_resting(&mut self, lines: &[ItemLink], start_epoch: u64) {
        if self.resting_count == 0 || (self.epoch_valid && start_epoch == self.epoch) {
            return;
        }
        let prev = self.ready.len();
        let (ready, idle, count) = (&mut self.ready, &self.idle, &mut self.resting_count);
        self.resting_by_src.retain(|_, list| {
            list.retain(|&i| {
                if idle[i].rests(&lines[i], false) {
                    return true;
                }
                *count -= 1;
                ready.push(i);
                false
            });
            !list.is_empty()
        });
        if self.ready.len() > prev {
            self.sort_ready(prev);
        }
    }

    /// 把刚确认空等的线登记到按源地址的索引表里。
    pub(super) fn park_resting(&mut self, i: usize, link: &ItemLink) {
        self.resting_count += 1;
        self.resting_by_src
            .entry(store_key(&link.src))
            .or_default()
            .push(i);
    }

    /// 刚访问的线 `after` 改变了全局补货计数时，仅唤醒其 `dst`/`src` 上编号大于 `after` 的休眠下游线。
    pub(super) fn cascade_after(
        &mut self,
        lines: &[ItemLink],
        after: usize,
        cascade: &mut BinaryHeap<Reverse<usize>>,
    ) {
        if self.resting_count == 0 {
            return;
        }
        let keys = [store_key(&lines[after].dst), store_key(&lines[after].src)];
        for (k_idx, key) in keys.into_iter().enumerate() {
            if k_idx == 1 && key == keys[0] {
                continue;
            }
            let Some(list) = self.resting_by_src.get_mut(&key) else {
                continue;
            };
            let (idle, count) = (&self.idle, &mut self.resting_count);
            list.retain(|&j| {
                if j > after && !idle[j].rests(&lines[j], false) {
                    *count -= 1;
                    cascade.push(Reverse(j));
                    false
                } else {
                    true
                }
            });
            if list.is_empty() {
                self.resting_by_src.remove(&key);
            }
        }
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

    /// 判断刚刚访问过的线是否可以放进休眠表。带门控的来源留在 `ready` 以保地址无关性。
    pub(super) fn can_park(idle: &Idle, link: &ItemLink) -> bool {
        idle.empty
            && idle.supply.as_ref().is_some_and(|w| !w.is_gated())
            && idle.knows(link)
            && link.pump.is_none()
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
            let ep_before = if managed && self.resting_count > 0 {
                crate::supply::epoch()
            } else {
                start_epoch
            };
            let link = &mut lines[i];
            let visited = visit_one(link, &mut self.idle[i], skip_count);
            if managed && Self::can_park(&self.idle[i], link) {
                self.park_resting(i, link);
            } else if !visited || link.pump.is_some() || !link.line.advance_in_flight(0, false) {
                self.ready.push(i);
            } else if let Some(t) = link.line.next_event_ms() {
                self.due.entry(t).or_default().push(i);
            } else {
                self.ready.push(i);
            }
            if visited && managed && self.resting_count > 0 && crate::supply::epoch() != ep_before {
                self.cascade_after(lines, i, &mut cascade);
            }
        }
        ready.clear();
        self.scratch = ready;
    }
}
