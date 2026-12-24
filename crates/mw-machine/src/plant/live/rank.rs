//! 有机器在等电或改过档位时，把申请按队伍先后重排。
//!
//! 分页的申请表始终按机器编号排列；这里另出一张排好队的表和两表之间的位置对照。
//! 没有人排队时两张表相同，不生成第二张。
use super::{LoadReq, Schedule};
use crate::turn::{PowerClass, Turn};
use std::cmp::Reverse;
use std::ops::Range;

#[derive(Default)]
pub(super) struct Ranked {
    pub loads: Vec<LoadReq>,
    /// 原表第 `i` 个申请在 `loads` 里的位置。
    pub order: Vec<usize>,
    /// 位置对照与上一次重排完全相同，没变的页可以沿用授权。
    pub same_order: bool,
    last: Vec<usize>,
    spans: Vec<(Turn, Range<usize>)>,
}

impl Ranked {
    fn push(&mut self, natural: &[LoadReq], from: Range<usize>) {
        for i in from {
            let id = self.loads.len();
            self.order[i] = id;
            self.loads.push(LoadReq { id, ..natural[i] });
        }
    }
}

impl Schedule {
    /// 按队伍重排 `self.loads`，写进 `self.ranked`。没有机器排队也没改过档位时返回 `false`。
    ///
    /// 次序与逐事件推进相同：在制按档位，外接用电器不动，开工按档位、等待时长、编号。
    pub(super) fn rank(&mut self) -> bool {
        let mut has_wait = false;
        let mut classes = 0u8;
        for page in &self.pages {
            for b in &page.bids {
                has_wait |= b.turn != Turn::default();
                if !b.running.is_empty() {
                    classes |= match b.turn.class {
                        PowerClass::Protected => 1,
                        PowerClass::Normal => 2,
                        PowerClass::Background => 4,
                    };
                }
            }
        }
        if !has_wait {
            return false;
        }
        let mut out = std::mem::take(&mut self.ranked);
        out.loads.clear();
        std::mem::swap(&mut out.order, &mut out.last);
        out.order.clear();
        out.order.resize(self.loads.len(), 0);
        let running: usize = self.pages.iter().map(|p| p.running.len()).sum();
        let starts: usize = self.pages.iter().map(|p| p.starts.len()).sum();

        if classes.count_ones() <= 1 {
            out.loads.extend_from_slice(&self.loads[..running]);
            for (i, slot) in out.order[..running].iter_mut().enumerate() {
                *slot = i;
            }
        } else {
            for (bit, class) in [
                (1, PowerClass::Protected),
                (2, PowerClass::Normal),
                (4, PowerClass::Background),
            ] {
                if classes & bit == 0 {
                    continue;
                }
                for page in &self.pages {
                    let at = page.running_offset;
                    for bid in page.bids.iter().filter(|b| b.turn.class == class) {
                        out.push(&self.loads, at + bid.running.start..at + bid.running.end);
                    }
                }
            }
        }
        out.push(&self.loads, running..self.loads.len() - starts);
        out.spans.clear();
        for page in &self.pages {
            let at = page.start_offset;
            out.spans.extend(
                page.bids
                    .iter()
                    .filter(|b| !b.starts.is_empty())
                    .map(|b| (b.turn, at + b.starts.start..at + b.starts.end)),
            );
        }
        // 稳定排序，同档同时长的保持编号顺序。
        out.spans
            .sort_by_key(|(turn, _)| (turn.class, Reverse(turn.waited_ms.unwrap_or(0))));
        let spans = std::mem::take(&mut out.spans);
        for (_, span) in &spans {
            out.push(&self.loads, span.clone());
        }
        out.spans = spans;
        out.same_order = out.order == out.last;
        self.ranked = out;
        true
    }
}
