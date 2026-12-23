//! 托管线集的休眠空线表：来源全局计数未变时整体跳过，有补货时按编号升序回流待处理队列。
use super::{Idle, Sleepers};
use crate::client::ItemLink;
use mw_power::PowerClient;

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
            let link = &lines[i];
            if idle[i].rests(link, false) {
                return true;
            }
            ready.push(i);
            false
        });
        if self.ready.len() > prev {
            self.sort_ready(prev);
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

    /// 判断刚刚访问过的线是否可以放进 `resting` 表。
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
}
