//! 平稳生产的页先攒着时间，不逐台记进度；有人要看、要改或到了事件点再一次记上。
//! 只有得电的机器在动、其余都不变时才攒，所以分几次记与一次记结果相同。
use super::super::super::{parallel::Cell, write_lock, Plant};
use super::super::{Schedule, ROWS};
use super::Page;
use std::sync::{Mutex, PoisonError};

/// 本页还没记到机器上的毫秒数。锁在记账期间一直拿着，别的读者会等它记完。
#[derive(Default)]
pub(in crate::plant::live) struct Owed(Mutex<u64>);

impl Page {
    /// 这段时间能不能先攒着，不逐台加锁记进度。
    pub(in crate::plant::live) fn can_defer(&self, dt: u64) -> bool {
        dt < self.next
            && self.waiting.is_empty()
            && self.unbid_cooling.is_empty()
            && self.idle_cooling.is_empty()
            && self.raw.count() == 0
            && self.watched.count() == 0
    }

    /// 推进 `dt` 实际需要逐台加锁的工作量；可整页攒着时为 0。
    pub(in crate::plant::live) fn advance_work(&self, dt: u64) -> usize {
        if self.can_defer(dt) {
            0
        } else {
            self.active.len()
                + self.waiting.len()
                + self.unbid_cooling.len()
                + self.idle_cooling.len()
        }
    }

    /// 这段时间能不能先攒着。有机器在降温、排队或被外面的句柄盯着时照常逐台记。
    pub(super) fn defer(&mut self, dt: u64) -> bool {
        let steady = self.can_defer(dt);
        if steady {
            *self
                .owed
                .0
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner) += dt;
        }
        steady
    }

    /// 取走本页攒下的毫秒数。已有独占借用时免锁。
    pub(super) fn take_owed(&mut self) -> u64 {
        std::mem::take(
            self.owed
                .0
                .get_mut()
                .unwrap_or_else(PoisonError::into_inner),
        )
    }

    /// 已有独占借用时直接结算攒下的时间，免锁。
    pub(in crate::plant::live) fn settle_mut(&mut self, cells: &[Cell]) {
        let dt = self.take_owed();
        if dt == 0 {
            return;
        }
        for &idx in &self.active {
            let bid = &self.bids[idx];
            write_lock(&cells[bid.row]).progress(dt, &self.on[bid.on.clone()]);
        }
    }

    /// 把攒下的时间记到各台机器上。授权位和在制名单变动之前必须先调用。
    pub fn settle(&self, cells: &[Cell]) {
        let mut owed = self.owed.0.lock().unwrap_or_else(PoisonError::into_inner);
        let dt = std::mem::take(&mut *owed);
        if dt == 0 {
            return;
        }
        for &idx in &self.active {
            let bid = &self.bids[idx];
            write_lock(&cells[bid.row]).progress(dt, &self.on[bid.on.clone()]);
        }
    }
}

impl Schedule {
    pub(in crate::plant::live) fn page_of(&self, id: usize) -> Option<&Page> {
        if self.rows == self.next_id {
            return self.pages.get(id / ROWS);
        }
        let at = self
            .pages
            .partition_point(|page| page.ids.last().is_some_and(|&last| last < id));
        self.pages.get(at)
    }
}

impl Plant {
    /// 读写 `id` 这台机器的进度之前调用。
    pub(in crate::plant) fn settle_row(&self, id: usize) {
        if let Some(page) = self.live.page_of(id) {
            page.settle(&self.parallel.cells);
        }
    }

    /// 机器表要变，或换一种推进方式之前调用。
    pub(in crate::plant) fn settle_rows(&self) {
        for page in &self.live.pages {
            page.settle(&self.parallel.cells);
        }
    }
}
