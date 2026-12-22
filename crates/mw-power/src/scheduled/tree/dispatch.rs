//! Ranked residual dispatch. Only a fully delivered request changes the
//! active supply lists. Partial routes are reversible in exact reverse order.
//!
//! 多端口储能的每个口是一路供给，几个口另外共用一份整台限额。限额见底的口在
//! 被找到时才从路径表里摘掉，记成一步“取走 0”，和取电一起按相反顺序撤回。

use super::charge::charge;
use super::shortfall::Shortfall;
use super::{Paths, Terminal, Tree, EMPTY, NONE};
use crate::shared::Pools;
use crate::supplies::Supplies;
use crate::{AllocInput, Allocation, Power, Wait};

pub(super) struct Supply {
    pub(super) terminal: Terminal,
    pub(super) node: usize,
    pub(super) left: Power,
    next: usize,
}

struct Draw {
    rank: usize,
    join: usize,
    /// 0 表示这个口因整台限额见底被摘掉，没有取电。
    amount: Power,
    cut: Option<usize>,
}

struct Dispatch<'a> {
    active: Supplies,
    supplies: Vec<Supply>,
    paths: Paths<'a>,
    trial: Vec<Draw>,
    pools: Pools,
    shortfall: Shortfall,
}

impl Tree {
    pub(in crate::scheduled) fn solve(&self, input: &AllocInput) -> Option<Allocation> {
        let mut active = Supplies::new(self.groups, self.order.len());
        let mut supplies = Vec::with_capacity(self.order.len());
        for &terminal in &self.order {
            let (port, left) = match terminal {
                Terminal::Source(i) => {
                    let s = &input.spec.sources[i];
                    (s.port, input.source_avail[i].min(s.max_output))
                }
                Terminal::Store(i) => (input.spec.stores[i].port, input.store_avail[i]),
            };
            let left = left.min(port.capacity());
            if left != 0 {
                let node = self.index[port.node];
                active.append(self.branches[node].root, supplies.len());
                supplies.push(Supply {
                    terminal,
                    node,
                    left,
                    next: NONE,
                });
            }
        }
        // A single short source benefits from the general solver's
        // all-load shortfall cache.
        if supplies.len() < 2 {
            return None;
        }
        let mut pools = Pools::discharge(input);
        for (rank, s) in supplies.iter().enumerate() {
            if let Terminal::Store(i) = s.terminal {
                pools.join(i, rank, self.branches[s.node].root);
            }
        }
        let mut paths = Paths {
            branches: &self.branches,
            state: vec![EMPTY; self.index.len()],
        };
        for (rank, s) in supplies.iter_mut().enumerate().rev() {
            s.next = std::mem::replace(&mut paths.state[s.node].local, rank);
        }
        for i in (0..paths.state.len()).rev() {
            paths.refresh(i);
        }
        let mut dispatch = Dispatch {
            active,
            supplies,
            paths,
            trial: Vec::new(),
            pools,
            shortfall: Shortfall::new(self.index.len(), self.groups),
        };
        let mut out = Allocation {
            source_out: vec![0; input.spec.sources.len()],
            store_out: vec![0; input.spec.stores.len()],
            store_in: vec![0; input.spec.stores.len()],
            ..Allocation::default()
        };
        out.loads = crate::solve::serve(input, |load| {
            dispatch.request(self.index[load.port.node], load.demand, &mut out)
        });
        // Charging adds to what delivery already uses and never reverses it.
        let mut used: Vec<i128> = dispatch.paths.state.iter().map(|s| s.flow.abs()).collect();
        charge(self, input, &mut dispatch.supplies, &mut used, &mut out);
        out.link_used = vec![0; input.spec.links.len()];
        for (b, used) in self.branches.iter().zip(used) {
            if b.edge != NONE {
                out.link_used[b.edge] = used as Power;
            }
        }
        Some(out)
    }
}

impl Dispatch<'_> {
    fn request(&mut self, load: usize, mut need: Power, out: &mut Allocation) -> Wait {
        let root = self.paths.branches[load].root;
        let first = self.active.local(root).next();
        let Some(mut lower_bound) = first else {
            return self.active.wait(root, None);
        };
        if self.active.single(root) {
            let have = self.available(lower_bound);
            if have > 0 && have < need {
                let at = self.supplies[lower_bound].node;
                let cut = self.shortfall.cut(&self.paths, load, lower_bound, at, have);
                return self
                    .active
                    .wait(root, cut.map(|edge| (lower_bound, Wait::Link(edge))));
            }
        }
        while need > 0 {
            let rank = self.paths.first(load, lower_bound);
            if rank == NONE {
                let failure = self.rollback(load, root);
                return self.active.wait(root, failure);
            }
            // Every draw either finishes the batch, exhausts this source,
            // or cuts its path. Paths from this same load can only lose
            // capacity in their search direction, so ranks increase.
            let s = &self.supplies[rank];
            let have = self.available(rank);
            if have == 0 {
                self.hide(rank);
                lower_bound = rank + 1;
                continue;
            }
            let (join, amount, cut) = self.paths.limit(load, s.node, need.min(have));
            debug_assert!(amount > 0);
            self.trial.push(Draw {
                rank,
                join,
                amount,
                cut,
            });
            if amount == s.left {
                self.paths.state[s.node].local = s.next;
            }
            self.paths
                .adjust(s.node, join, -i128::from(amount), amount == s.left);
            self.paths.adjust(load, join, i128::from(amount), false);
            lower_bound = rank + 1;
            need -= amount;
            // 这一笔用完了整台限额而口上还有余量：马上摘掉，否则它还排在
            // 下界之前，查找会提前停在更靠后的供给上。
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
        self.shortfall.forget(root);
        let mut emptied = Vec::new();
        self.pools.settle(|rank, root, empty| {
            if empty {
                emptied.push((rank, root));
            }
        });
        // 限额见底的口同时从供给链和路径表里摘掉，之后的查找不会再碰到。
        for (rank, root) in emptied {
            if self.supplies[rank].left != 0 {
                self.supplies[rank].left = 0;
                self.active.exhaust(root, rank);
                self.unlist(rank);
            }
        }
        Wait::None
    }

    /// 本批内摘掉一个限额见底的口（它是所在节点链上的第一个）。
    fn hide(&mut self, rank: usize) {
        let (node, next) = (self.supplies[rank].node, self.supplies[rank].next);
        self.trial.push(Draw {
            rank,
            join: node,
            amount: 0,
            cut: None,
        });
        self.paths.state[node].local = next;
        self.paths.adjust(node, node, 0, true);
    }

    /// 把一路供给从它所在节点的链上摘下；已经不在链上就什么都不做。
    fn unlist(&mut self, rank: usize) {
        let (node, next) = (self.supplies[rank].node, self.supplies[rank].next);
        let mut at = self.paths.state[node].local;
        if at == rank {
            self.paths.state[node].local = next;
            self.paths.adjust(node, node, 0, true);
            return;
        }
        while at != NONE && self.supplies[at].next != rank {
            at = self.supplies[at].next;
        }
        if at != NONE {
            self.supplies[at].next = next;
        }
    }

    /// 这个口此刻还能放出多少：自己的余量，再受整台限额约束。
    fn available(&self, rank: usize) -> Power {
        let s = &self.supplies[rank];
        let Terminal::Store(i) = s.terminal else {
            return s.left;
        };
        let pending = self
            .trial
            .iter()
            .filter_map(|d| match self.supplies[d.rank].terminal {
                Terminal::Store(j) => Some((j, d.amount)),
                Terminal::Source(_) => None,
            });
        self.pools.cap(i, s.left, pending)
    }

    // The reference reports the LAST failed rank, which may precede a
    // successful partial draw. Undo later draws before inspecting a skipped
    // path, since a later saturation could hide its original bottleneck.
    fn rollback(&mut self, load: usize, root: usize) -> Option<(usize, Wait)> {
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
                failure = Some((rank, Wait::Link(cut.unwrap())));
                break;
            }
            // 同一个口可能先取过电、随后又因限额见底被摘掉，两步都撤。
            while self.trial.last().is_some_and(|d| d.rank == rank) {
                let draw = self.trial.pop().expect("checked");
                self.paths.undo(load, &draw, &self.supplies[draw.rank]);
                if let Some(edge) = draw.cut {
                    failure = Some((rank, Wait::Link(edge)));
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
    fn undo(&mut self, load: usize, draw: &Draw, s: &Supply) {
        self.state[s.node].local = draw.rank;
        if draw.amount == 0 {
            self.adjust(s.node, s.node, 0, true);
            return;
        }
        self.adjust(load, draw.join, -i128::from(draw.amount), false);
        self.adjust(
            s.node,
            draw.join,
            i128::from(draw.amount),
            s.left == draw.amount,
        );
    }
}
