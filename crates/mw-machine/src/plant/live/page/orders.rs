//! 给本页空出来的机器排下一单，并让确定开不了工的机器睡下。
use super::super::super::{parallel::Cell, read_lock, write_lock};
use super::super::Policy;
use super::Page;
use mw_power::Wait;

impl Page {
    pub fn open(&self) -> usize {
        if self.sealed {
            0
        } else {
            self.inspect.except(self.full).count()
        }
    }

    pub fn orders(&mut self, cells: &[Cell], base: usize, policy: &Policy<'_>, retry: bool) {
        self.proposed.clear();
        self.retry = false;
        self.apply_err = None;
        if self.sealed {
            return;
        }
        for i in self.inspect.except(self.full).iter() {
            let mut m = read_lock(&cells[base + i]);
            if m.batches.len() >= m.slots {
                self.full.set(i, true);
                continue;
            }
            let exhausted = m.remaining_batches() == 0;
            if exhausted {
                if !m.batches.is_empty() {
                    // 策略可以看整台机器，在制进度也要是准的。
                    drop(m);
                    self.settle(cells);
                    m = read_lock(&cells[base + i]);
                }
                if let Some((recipe, n)) = policy(self.ids[i], &m) {
                    self.proposed.push((base + i, recipe, n));
                    continue;
                }
            }
            // 等待原料或输出空间，无在制、无共享槽。物品端面有精确写通知。
            // 上次的缺电原因还要由本轮分配清除，裸句柄和液罐则每次复查。
            if m.batches.is_empty()
                && m.last_wait == Wait::None
                && m.turn.waited_ms.is_none()
                && !m.is_cooling()
                && !self.raw.has(i)
                && m.tanks_in.is_empty()
                && m.tanks_out.is_empty()
                && (exhausted || m.startable().is_err())
            {
                self.inspect.set(i, false);
                self.requested.set(i, false);
            } else if retry && !exhausted && !self.requested.has(i) {
                self.retry |= m.startable().is_ok();
            }
        }
    }

    pub fn proposal_count(&self) -> usize {
        self.proposed.len()
    }

    pub fn apply_orders_buf(&mut self, cells: &[Cell], retry: bool) {
        self.apply_err = None;
        for (row, recipe, n) in self.proposed.drain(..) {
            let mut m = write_lock(&cells[row]);
            if let Err(err) = m.set_order(recipe, n, 0) {
                self.apply_err = Some(err);
                return;
            }
            self.retry |= retry && m.startable().is_ok();
        }
    }

    pub fn take_apply_result(&mut self) -> Result<bool, &'static str> {
        if let Some(err) = self.apply_err.take() {
            return Err(err);
        }
        Ok(self.retry)
    }
}
