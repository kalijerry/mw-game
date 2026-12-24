//! 深树上判定一份申请供不供得上，不沿父链逐格走。
//!
//! 每个节点有两个数：还能再送进来多少（`room`），以及自己多出来、本来就送不出去的
//! 电（`slack`，先用它，不动上游）。所以某处最多还能批 `min(room, 上游能批的 + slack)`。
//! 这种式子首尾相接后还是同一种形状，可以按段汇总。
//!
//! 把树拆成几条长链，任一节点到根最多经过对数条链，每条链配一棵线段树。
//! 批准时从申请处往上减，遇到多余的电就先扣掉它；多余的电只减不增，每处最多扣光一次。

mod headroom;
use super::compact::Branch;
use super::NONE;
pub(super) use headroom::Headroom;
use headroom::SHORT;
use std::ops::Range;

#[derive(Clone, Copy)]
pub(super) struct Chain {
    /// 链顶的上游节点。
    pub(super) above: u32,
    /// 这条链的线段树在 `spans` 里的起点，和叶子层的宽度。
    pub(super) base: u32,
    pub(super) width: u32,
    /// 长链在 [`Headroom`] 线段树里的起点；短链为 [`NONE`]。
    pub(super) h_base: u32,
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
    /// 长链（`width > SHORT`）在 [`Headroom`] 里的总格数与链下标。
    pub(super) long_spans: usize,
    pub(super) long: Vec<u32>,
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
                    h_base: NONE,
                });
            }
        }
        for (i, (chain, length)) in this.chains.iter_mut().zip(lengths).enumerate() {
            chain.width = length.next_power_of_two();
            chain.base = this.spans as u32;
            this.spans += 2 * chain.width as usize;
            if chain.width > SHORT {
                chain.h_base = this.long_spans as u32;
                this.long_spans += 2 * chain.width as usize;
                this.long.push(i as u32);
            }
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
