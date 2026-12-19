//! 所有管线先在端点封闭的状态下走到同一时刻，再交接货物并传播可用库存和空位。
use crate::system::{ItemLinkEntry, LogisticsSystem};
use mw_logistics::store::{ItemStore, Nothing};
use mw_logistics::{ItemId, Stack};
use mw_world::BlockPos;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, VecDeque};

/// 本次命令需要重新结算的物品线范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettleScope {
    None,
    Link(usize),
    Outgoing(BlockPos),
}

// 交付后可能立即装入同样数量的货物，不能用在途总量的净变化判断是否需要重试。
struct Endpoint<'a> {
    store: &'a mut dyn ItemStore,
    changed: bool,
}

impl ItemStore for Endpoint<'_> {
    fn give(&mut self, stack: Stack) -> u32 {
        let n = self.store.give(stack);
        self.changed |= n != 0;
        n
    }

    fn take(&mut self, max: u32, filter: &dyn Fn(ItemId) -> bool) -> Option<Stack> {
        let stack = self.store.take(max, filter);
        self.changed |= stack.is_some();
        stack
    }
}

impl ItemLinkEntry {
    fn align(&mut self, now: u64) {
        let line = &mut self.link.line;
        let dt = now.saturating_sub(line.now_ms());
        if dt == 0 {
            return;
        }
        // 停用数月后可能仍有在途货物。封闭端点下，最多 1024 段各耗 1000 ms
        // 后所有货物必已停稳。限制步长，避免段内耗时加上整个等待期时溢出。
        let step = dt.min(u64::from(u32::MAX / 2));
        line.advance(step, &mut Nothing, &mut Nothing);
        if step < dt {
            debug_assert!(line.next_event_ms().is_none());
            let mut state = line.capture();
            state.now_ms = now;
            line.restore(state).expect("本线状态");
        }
    }

    fn hand_off(&mut self) -> (bool, bool) {
        // 本模块登记的箱间线都是无泵管段，只有管线本身会向箱子取货。
        debug_assert!(self.link.pump.is_none());
        let mut src = self.link.src.write().unwrap_or_else(|e| e.into_inner());
        let mut dst = self.link.dst.write().unwrap_or_else(|e| e.into_inner());
        let mut from = Endpoint {
            store: &mut *src,
            changed: false,
        };
        let mut to = Endpoint {
            store: &mut *dst,
            changed: false,
        };
        self.link.line.advance(0, &mut from, &mut to);
        (from.changed, to.changed)
    }
}

impl LogisticsSystem {
    pub(super) fn settle_items(&mut self, now: u64, scope: SettleScope, seed_active: bool) {
        if self.item_links.is_empty() {
            self.settled_ms = self.settled_ms.max(now);
            return;
        }
        let need_active = seed_active || now > self.settled_ms;
        if !need_active && matches!(scope, SettleScope::None) {
            return;
        }

        // 两阶段传播队列：Pass 1 使用最小堆按登记序号升序执行，
        // Pass 2 使用双端队列按 FIFO 顺序处理回退重试，与原 0..M 顺序一致。
        let mut pass1: BinaryHeap<Reverse<usize>> = BinaryHeap::new();
        let mut pass2: VecDeque<usize> = VecDeque::new();
        let mut waiting: BTreeSet<usize> = BTreeSet::new();

        if need_active {
            for &i in &self.active_item_links {
                if self.item_links[i]
                    .link
                    .line
                    .next_event_ms()
                    .is_some_and(|t| t <= now)
                    && waiting.insert(i)
                {
                    pass1.push(Reverse(i));
                }
            }
        }
        match scope {
            SettleScope::None => {}
            SettleScope::Link(idx) => {
                if waiting.insert(idx) {
                    pass1.push(Reverse(idx));
                }
            }
            SettleScope::Outgoing(pos) => {
                for &id in self.outgoing.get(&pos).into_iter().flatten() {
                    if waiting.insert(id) {
                        pass1.push(Reverse(id));
                    }
                }
            }
        }

        let mut in_pass1 = true;
        while let Some(i) = if in_pass1 {
            if let Some(Reverse(idx)) = pass1.pop() {
                Some(idx)
            } else {
                in_pass1 = false;
                pass2.pop_front()
            }
        } else {
            pass2.pop_front()
        } {
            waiting.remove(&i);
            let line = &mut self.item_links[i];
            line.align(now);
            let (freed, delivered) = line.hand_off();
            let (src_pos, dst_pos) = (line.src_pos, line.dst_pos);
            if line.link.line.next_event_ms().is_some() {
                self.active_item_links.insert(i);
            } else {
                self.active_item_links.remove(&i);
            }
            let mut retry = |ids: Option<&Vec<usize>>| {
                for &id in ids.into_iter().flatten() {
                    if waiting.insert(id) {
                        if in_pass1 && id > i {
                            pass1.push(Reverse(id));
                        } else {
                            pass2.push_back(id);
                        }
                    }
                }
            };
            if freed {
                retry(self.incoming.get(&src_pos));
            }
            if delivered {
                retry(self.outgoing.get(&dst_pos));
            }
        }
        self.settled_ms = self.settled_ms.max(now);
    }
}
