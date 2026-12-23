//! 各段电缆还剩多少余量，按链分段汇总，一次取电不必沿父链逐格走。
//!
//! 充电只会让流量变大，所以电缆满了就不会再通：满的那段记成 [`FREE`]，
//! 往后的路径也不会再经过它。

use super::chains::{Chain, Chains};
use super::compact::Branch;
use std::ops::Range;

/// 比任何余量都大。余量至多 2^61，减去别处欠的数之后仍不会误认成满了。
const FREE: i64 = 1 << 62;

/// 链上连续的一段。
#[derive(Clone, Copy)]
struct Span {
    /// 段内最小余量，已扣掉本层的 `owed`，没扣上层的。
    least: i64,
    /// 整段每处都要减去的数。
    owed: i64,
}

/// 链不比这长就直接逐格读写用量，不建线段树。
const SHORT: u32 = 16;

pub(super) struct Residual<'a> {
    chains: &'a Chains,
    branches: &'a [Branch],
    /// 要算的那几张电网。
    networks: &'a [Range<usize>],
    /// 各段电缆的用量。长链上的要到 [`Self::finish`] 才写回。
    used: &'a mut [i64],
    spans: Vec<Span>,
    /// 上次 [`Self::limit`] 走过的各段：链、从链顶数的起止位置（含）。
    route: Vec<(Chain, u32, u32)>,
}

impl<'a> Residual<'a> {
    pub(super) fn new(
        chains: &'a Chains,
        branches: &'a [Branch],
        networks: &'a [Range<usize>],
        used: &'a mut [i64],
    ) -> Self {
        let empty = Span {
            least: FREE,
            owed: 0,
        };
        let mut spans = vec![empty; chains.spans];
        for chain in long(chains, networks) {
            let (spans, width) = (&mut spans[chain.range()], chain.width as usize);
            for (span, &node) in spans.iter_mut().zip(&chains.nodes[chain.range()]) {
                // 叶子层以外和链尾之后都没有节点。
                if let Some(b) = branches.get(node as usize) {
                    let left = b.capacity - used[node as usize];
                    span.least = if left > 0 { left } else { FREE };
                }
            }
            for i in (1..width).rev() {
                spans[i].least = spans[2 * i].least.min(spans[2 * i + 1].least);
            }
        }
        Self {
            chains,
            branches,
            networks,
            used,
            spans,
            route: Vec::new(),
        }
    }

    /// 两处之间最多还能过多少，不超过 `max`。两处须由没满的电缆连着。
    pub(super) fn limit(&mut self, a: usize, b: usize, max: i64) -> i64 {
        self.route.clear();
        let (mut a, mut b) = (a as u32, b as u32);
        loop {
            let ((one, i), (two, j)) = (self.chains.of(a), self.chains.of(b));
            if one.base == two.base {
                if i != j {
                    self.route.push((one, i.min(j) + 1, i.max(j)));
                }
                break;
            }
            // 先序编号里祖先在前，所以链顶靠后的那条链不含公共祖先。
            if self.head(one) > self.head(two) {
                self.route.push((one, 0, i));
                a = one.above;
            } else {
                self.route.push((two, 0, j));
                b = two.above;
            }
        }
        self.route.iter().fold(max, |room, &(chain, from, to)| {
            if chain.width > SHORT {
                let spans = &self.spans[chain.range()];
                return room.min(least(spans, 1, chain.width, from, to));
            }
            let nodes = &self.chains.nodes[chain.leaves(from, to)];
            nodes.iter().fold(room, |room, &at| {
                room.min(self.branches[at as usize].capacity - self.used[at as usize])
            })
        })
    }

    /// 上次问过的那条路上都用掉 `amount`。刚好满的节点（指它上面那段电缆）记进 `full`。
    pub(super) fn spend(&mut self, amount: i64, full: &mut Vec<u32>) {
        for &(chain, from, to) in &self.route {
            if chain.width > SHORT {
                Spend {
                    spans: &mut self.spans[chain.range()],
                    nodes: &self.chains.nodes[chain.range()],
                    amount,
                    full,
                }
                .walk(1, chain.width, from, to, 0);
                continue;
            }
            for &at in &self.chains.nodes[chain.leaves(from, to)] {
                self.used[at as usize] += amount;
                if self.used[at as usize] == self.branches[at as usize].capacity {
                    full.push(at);
                }
            }
        }
    }

    /// 把长链上的用量写回去。
    pub(super) fn finish(mut self) {
        for chain in long(self.chains, self.networks) {
            let spans = &mut self.spans[chain.range()];
            let nodes = &self.chains.nodes[chain.range()];
            let width = chain.width as usize;
            for i in 2..2 * width {
                let owed = spans[i / 2].owed;
                spans[i].owed += owed;
            }
            for (span, &node) in spans[width..].iter().zip(&nodes[width..]) {
                let Some(b) = self.branches.get(node as usize) else {
                    break;
                };
                // 叶子的 `owed` 这时是上面各层的总和。
                let left = match span.least {
                    FREE => 0,
                    least => least - span.owed,
                };
                self.used[node as usize] = b.capacity - left;
            }
        }
    }

    fn head(&self, chain: Chain) -> u32 {
        self.chains.nodes[(chain.base + chain.width) as usize]
    }
}

/// 这几张电网里要建线段树的链。
fn long<'a>(chains: &'a Chains, networks: &'a [Range<usize>]) -> impl Iterator<Item = &'a Chain> {
    let all = networks.iter().flat_map(|n| chains.within(n));
    all.filter(|chain| chain.width > SHORT)
}

fn least(spans: &[Span], i: usize, width: u32, from: u32, to: u32) -> i64 {
    if from == 0 && to + 1 >= width {
        return spans[i].least;
    }
    let half = width / 2;
    let mut best = FREE;
    if from < half {
        best = least(spans, 2 * i, half, from, to.min(half - 1));
    }
    if to >= half {
        let from = from.saturating_sub(half);
        best = best.min(least(spans, 2 * i + 1, half, from, to - half));
    }
    best - spans[i].owed
}

struct Spend<'a> {
    spans: &'a mut [Span],
    nodes: &'a [u32],
    amount: i64,
    full: &'a mut Vec<u32>,
}

impl Spend<'_> {
    /// `above` 是上面各层欠的总数。
    fn walk(&mut self, i: usize, width: u32, from: u32, to: u32, above: i64) {
        if from == 0 && to + 1 >= width {
            self.spans[i].least -= self.amount;
            if width > 1 {
                self.spans[i].owed += self.amount;
            }
            self.close(i, width, above);
            return;
        }
        let (half, above) = (width / 2, above + self.spans[i].owed);
        if from < half {
            self.walk(2 * i, half, from, to.min(half - 1), above);
        }
        if to >= half {
            let from = from.saturating_sub(half);
            self.walk(2 * i + 1, half, from, to - half, above);
        }
        self.pull(i);
    }

    /// 找出这一段里余量刚好用完的。
    fn close(&mut self, i: usize, width: u32, above: i64) {
        if self.spans[i].least != above {
            return;
        }
        if width == 1 {
            self.spans[i].least = FREE;
            self.full.push(self.nodes[i]);
            return;
        }
        let above = above + self.spans[i].owed;
        self.close(2 * i, width / 2, above);
        self.close(2 * i + 1, width / 2, above);
        self.pull(i);
    }

    fn pull(&mut self, i: usize) {
        let least = self.spans[2 * i].least.min(self.spans[2 * i + 1].least);
        self.spans[i].least = least - self.spans[i].owed;
    }
}
