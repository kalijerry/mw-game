//! 深树上判定一份申请供不供得上，不沿父链逐格走。
//!
//! 每个节点有两个数：还能再送进来多少（`room`），以及自己多出来、本来就送不出去的
//! 电（`slack`，先用它，不动上游）。所以某处最多还能批 `min(room, 上游能批的 + slack)`。
//! 这种式子首尾相接后还是同一种形状，可以按段汇总。
//!
//! 把树拆成几条长链，任一节点到根最多经过对数条链，每条链配一棵线段树。
//! 批准时从申请处往上减，遇到多余的电就先扣掉它；多余的电只减不增，每处最多扣光一次。

use super::compact::Branch;
use super::NONE;
use std::ops::Range;

const FREE: i64 = i64::MAX;

/// 一段连续的节点合起来：上游能批 `x` 时，最下面那个能批 `min(room, x + slack)`。
#[derive(Clone, Copy)]
struct Span {
    room: i64,
    slack: i64,
    /// 整段每个节点都还要减去的 `room`，还没传到下一层。只在整段没有多余的电时才欠。
    owed: i64,
}

const PASS: Span = Span {
    room: FREE,
    slack: 0,
    owed: 0,
};

#[derive(Clone, Copy)]
pub(super) struct Chain {
    /// 链顶的上游节点。
    pub(super) above: u32,
    /// 这条链的线段树在 `spans` 里的起点，和叶子层的宽度。
    pub(super) base: u32,
    pub(super) width: u32,
}

impl Chain {
    /// 这条链在各格里占的区间。
    pub(super) fn range(self) -> Range<usize> {
        self.base as usize..(self.base + 2 * self.width) as usize
    }

    /// 从链顶数第 `from` 到 `to`（含）个节点占的格子。
    pub(super) fn leaves(self, from: u32, to: u32) -> Range<usize> {
        let first = self.base + self.width;
        (first + from) as usize..(first + to + 1) as usize
    }
}

/// 树怎么拆成链。只随接线变。
#[derive(Default)]
pub(super) struct Chains {
    /// 每个节点在哪条链，从链顶数第几个。
    place: Vec<(u32, u32)>,
    chains: Vec<Chain>,
    /// 所有链的线段树一共多少格。
    pub(super) spans: usize,
    /// 线段树的叶子是哪个节点，与各格同下标。
    pub(super) nodes: Vec<u32>,
}

impl Chains {
    pub(super) fn new(branches: &[Branch]) -> Self {
        // 每个节点沿最大的子树往下接。
        let mut heavy = vec![NONE; branches.len()];
        let size = |at: usize| branches[at].end as usize - at;
        for (at, b) in branches.iter().enumerate() {
            if b.parent != NONE {
                let best = &mut heavy[b.parent as usize];
                if *best == NONE || size(at) > size(*best as usize) {
                    *best = at as u32;
                }
            }
        }
        let mut this = Self {
            place: Vec::with_capacity(branches.len()),
            ..Self::default()
        };
        let mut lengths: Vec<u32> = Vec::new();
        for (at, b) in branches.iter().enumerate() {
            if b.parent != NONE && heavy[b.parent as usize] == at as u32 {
                let chain = this.place[b.parent as usize].0;
                this.place.push((chain, lengths[chain as usize]));
                lengths[chain as usize] += 1;
            } else {
                this.place.push((lengths.len() as u32, 0));
                lengths.push(1);
                this.chains.push(Chain {
                    above: b.parent,
                    base: 0,
                    width: 0,
                });
            }
        }
        for (chain, length) in this.chains.iter_mut().zip(lengths) {
            chain.width = length.next_power_of_two();
            chain.base = this.spans as u32;
            this.spans += 2 * chain.width as usize;
        }
        this.nodes = vec![NONE; this.spans];
        for at in 0..branches.len() as u32 {
            let (chain, place) = this.of(at);
            this.nodes[(chain.base + chain.width + place) as usize] = at;
        }
        this
    }

    /// 一张电网的所有链。`network` 是它的节点编号区间，链按先序编号，所以也连在一起。
    pub(super) fn within(&self, network: &Range<usize>) -> &[Chain] {
        let chain = |at: usize| {
            let first = self.place.get(at).map(|&(chain, _)| chain as usize);
            first.unwrap_or(self.chains.len())
        };
        &self.chains[chain(network.start)..chain(network.end)]
    }

    /// 节点在哪条链，从链顶数第几个。
    pub(super) fn of(&self, at: u32) -> (Chain, u32) {
        let (chain, place) = self.place[at as usize];
        (self.chains[chain as usize], place)
    }
}

/// 各处此刻还能批多少。只会越批越少。
pub(super) struct Headroom<'a> {
    chains: &'a Chains,
    spans: Vec<Span>,
    /// 各处能批的上限，早先算的，可能偏大。超过它的不必细查。
    most: Vec<i64>,
    route: Vec<(Chain, u32)>,
}

impl<'a> Headroom<'a> {
    /// `spare` 是每片子树在不计上游电缆时还能往外送多少，见 [`super::grants`]。
    pub(super) fn new(chains: &'a Chains, branches: &[Branch], spare: &[i64]) -> Self {
        let mut spans = vec![PASS; chains.spans];
        let mut most: Vec<i64> = Vec::with_capacity(branches.len());
        for ((b, &spare), &(chain, at)) in branches.iter().zip(spare).zip(&chains.place) {
            let chain = chains.chains[chain as usize];
            let leaf = Span {
                room: spare + b.capacity,
                // 根没有上游，用不着这个数。
                slack: if b.parent == NONE {
                    0
                } else {
                    (spare - b.capacity).max(0)
                },
                owed: 0,
            };
            spans[(chain.base + chain.width + at) as usize] = leaf;
            let above = most.get(b.parent as usize).copied().unwrap_or(FREE);
            most.push(leaf.room.min(above.saturating_add(leaf.slack)));
        }
        for chain in &chains.chains {
            let spans = &mut spans[chain.base as usize..][..2 * chain.width as usize];
            for i in (1..chain.width as usize).rev() {
                pull(spans, i);
            }
        }
        Self {
            chains,
            spans,
            most,
            route: Vec::new(),
        }
    }

    /// 能整份供上就记下来。
    pub(super) fn grant(&mut self, node: usize, demand: i64) -> bool {
        if demand > self.most[node] {
            return false;
        }
        self.route.clear();
        let mut at = node as u32;
        while at != NONE {
            let (chain, place) = self.chains.place[at as usize];
            let chain = self.chains.chains[chain as usize];
            self.route.push((chain, place));
            at = chain.above;
        }
        let mut room = FREE;
        for &(chain, place) in self.route.iter().rev() {
            room = below(self.tree(chain), chain.width as usize, place as usize, room);
        }
        if demand > room {
            self.most[node] = room;
            return false;
        }
        let mut less = demand;
        for i in 0..self.route.len() {
            let (chain, place) = self.route[i];
            let spans = &mut self.spans[chain.base as usize..][..2 * chain.width as usize];
            pay(
                spans,
                1,
                chain.width as usize,
                place as usize + 1,
                &mut less,
            );
            if less == 0 {
                break;
            }
        }
        true
    }

    fn tree(&self, chain: Chain) -> &[Span] {
        &self.spans[chain.base as usize..][..2 * chain.width as usize]
    }
}

fn pull(spans: &mut [Span], i: usize) {
    let (upper, lower) = (spans[2 * i], spans[2 * i + 1]);
    spans[i] = Span {
        room: lower.room.min(upper.room.saturating_add(lower.slack)),
        slack: upper.slack.saturating_add(lower.slack),
        owed: 0,
    };
}

/// 链的上游能批 `room` 时，链上第 `place` 个能批多少。
fn below(spans: &[Span], mut width: usize, place: usize, mut room: i64) -> i64 {
    let (mut i, mut owed, mut place) = (1, 0, place);
    while width > 1 {
        owed += spans[i].owed;
        width /= 2;
        i *= 2;
        if place >= width {
            let upper = spans[i];
            room = (upper.room - owed).min(room.saturating_add(upper.slack));
            place -= width;
            i += 1;
        }
    }
    (spans[i].room - owed).min(room.saturating_add(spans[i].slack))
}

/// 从链上前 `count` 个的最后一个往上减 `less`，遇到多余的电先扣，扣完为止。
fn pay(spans: &mut [Span], i: usize, width: usize, count: usize, less: &mut i64) {
    let span = &mut spans[i];
    if count >= width && span.slack == 0 {
        span.room -= *less;
        span.owed += *less;
        return;
    }
    if width == 1 {
        let used = span.slack.min(*less);
        span.room -= *less;
        span.slack -= used;
        *less -= used;
        return;
    }
    let owed = std::mem::take(&mut span.owed);
    let half = width / 2;
    for child in [2 * i, 2 * i + 1] {
        spans[child].room -= owed;
        spans[child].owed += owed;
    }
    if count > half {
        pay(spans, 2 * i + 1, half, count - half, less);
    }
    if *less > 0 {
        pay(spans, 2 * i, half, count.min(half), less);
    }
    pull(spans, i);
}
