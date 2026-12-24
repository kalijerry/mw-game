//! 从 `dispatch` 拆出：`request`、`rollback`、`undo`。

use super::*;

impl Dispatch<'_> {
    pub(super) fn request(&mut self, load: usize, mut need: Power, out: &mut Allocation) -> Wait {
        let root = self.paths.branches[load].root as usize;
        let first = self.active.local(root).next();
        let Some(first) = first else {
            return self.active.wait(root, None);
        };
        let mut lower_bound = first as u32;
        while need > 0 {
            let rank = self.paths.first(load, lower_bound);
            if rank == NONE {
                let failure = self.rollback(load, root);
                return self.active.wait(root, failure);
            }
            // Every draw either finishes the batch, exhausts this source,
            // or cuts its path. Paths from this same load can only lose
            // capacity in their search direction, so ranks increase.
            let s = &self.supplies[rank as usize];
            let have = self.available(rank as usize);
            if have == 0 {
                self.hide(rank as usize);
                lower_bound = rank + 1;
                continue;
            }
            let (join, amount, cut) = self.paths.limit(load, s.node, need.min(have));
            debug_assert!(amount > 0);
            self.trial.push(Draw {
                rank: rank as usize,
                join,
                amount,
                cut,
            });
            if amount == s.left {
                self.paths.state[s.node].local = s.next;
            }
            self.paths
                .adjust(s.node, join, -(amount as i64), amount == s.left);
            self.paths.adjust(load, join, amount as i64, false);
            lower_bound = rank + 1;
            need -= amount;
            // 这一笔用完了整台限额而口上还有余量：马上摘掉，否则它还排在
            // 下界之前，查找会提前停在更靠后的供给上。
            let rank = rank as usize;
            if need > 0 && self.supplies[rank].left > amount && self.available(rank) == 0 {
                self.hide(rank);
            }
        }
        for draw in self.trial.drain(..) {
            // 摘掉的口不必放回：整台限额到这里确实见底了。
            if draw.amount == 0 {
                continue;
            }
            let s = &mut self.supplies[draw.rank];
            s.left -= draw.amount;
            match s.terminal {
                Terminal::Source(i) => out.source_out[i] += draw.amount,
                Terminal::Store(i) => {
                    out.store_out[i] += draw.amount;
                    self.pools.take(i, draw.amount);
                }
            }
            if s.left == 0 {
                self.active.exhaust(root, draw.rank);
            }
        }
        self.retire_emptied();
        Wait::None
    }

    // The reference reports the LAST failed rank, which may precede a
    // successful partial draw. Undo later draws before inspecting a skipped
    // path, since a later saturation could hide its original bottleneck.
    pub(super) fn rollback(&mut self, load: usize, root: usize) -> Option<(usize, Wait)> {
        let mut failure = None;
        let mut ranks = self.active.reversed(root);
        while failure.is_none() {
            let Some(rank) = ranks.next() else {
                break;
            };
            // 整台限额早先已见底的口不在供给链里，撤到它时直接放回。
            while self.trial.last().is_some_and(|d| d.rank > rank) {
                let draw = self.trial.pop().expect("checked");
                debug_assert_eq!(draw.amount, 0);
                self.paths.undo(load, &draw, &self.supplies[draw.rank]);
            }
            if self.trial.last().is_none_or(|d| d.rank != rank) {
                // 整台限额已见底的口没有被试过，不算失败。
                if self.available(rank) == 0 {
                    continue;
                }
                let s = &self.supplies[rank];
                let (_, amount, cut) = self.paths.limit(load, s.node, s.left);
                debug_assert_eq!(amount, 0);
                failure = Some((rank, Wait::Link(cut.unwrap() as usize)));
                break;
            }
            // 同一个口可能先取过电、随后又因限额见底被摘掉，两步都撤。
            while self.trial.last().is_some_and(|d| d.rank == rank) {
                let draw = self.trial.pop().expect("checked");
                self.paths.undo(load, &draw, &self.supplies[draw.rank]);
                if let Some(edge) = draw.cut {
                    failure = Some((rank, Wait::Link(edge as usize)));
                }
            }
        }
        while let Some(draw) = self.trial.pop() {
            self.paths.undo(load, &draw, &self.supplies[draw.rank]);
        }
        failure
    }
}

impl Paths<'_> {
    pub(super) fn undo(&mut self, load: usize, draw: &Draw, s: &Supply) {
        self.state[s.node].local = draw.rank as u32;
        if draw.amount == 0 {
            self.adjust(s.node, s.node, 0, true);
            return;
        }
        self.adjust(load, draw.join, -(draw.amount as i64), false);
        self.adjust(s.node, draw.join, draw.amount as i64, s.left == draw.amount);
    }
}
