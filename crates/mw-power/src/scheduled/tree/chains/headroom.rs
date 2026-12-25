//! 深树上各节点还能批多少，复用缓冲；短链（含全部单节点叶链）直接存叶值，长链才建线段树。
use super::{Chain, Chains, NONE};
use crate::scheduled::tree::compact::Branch;
use crate::PageExecutor;

pub(super) const FREE: i64 = i64::MAX;
/// 长度不超过该值的链跳过线段树，直接顺序扫描叶子。
pub(super) const SHORT: u32 = 16;

#[derive(Clone, Copy)]
struct Leaf {
    room: i64,
    slack: i64,
}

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

/// 各处此刻还能批多少。只会越批越少。
#[derive(Default)]
pub(in crate::scheduled::tree) struct Headroom {
    leaves: Vec<Leaf>,
    /// 仅存放长链（`width > SHORT`）的线段树，每条链独立一段以便并行构建。
    spans: Vec<Vec<Span>>,
    /// 各处能批的上限，早先算的，可能偏大。超过它的不必细查。
    most: Vec<i64>,
    route: Vec<(Chain, u32)>,
}

impl Headroom {
    /// 用新的 `spare` 重置缓冲。`spare` 是每片子树在不计上游电缆时还能往外送多少。
    pub(in crate::scheduled::tree) fn reset(
        &mut self,
        chains: &Chains,
        branches: &[Branch],
        spare: &[i64],
        pool: &impl PageExecutor,
    ) {
        let n = branches.len();
        if self.leaves.len() != n {
            self.leaves.resize(n, Leaf { room: 0, slack: 0 });
        }
        if self.most.len() != n {
            self.most.resize(n, 0);
        }
        for (at, ((b, &spare), leaf)) in
            branches.iter().zip(spare).zip(&mut self.leaves).enumerate()
        {
            let room = spare + b.capacity;
            // 根没有上游，用不着这个数。
            let slack = if b.parent == NONE {
                0
            } else {
                (spare - b.capacity).max(0)
            };
            *leaf = Leaf { room, slack };
            let above = if b.parent == NONE {
                FREE
            } else {
                self.most[b.parent as usize]
            };
            self.most[at] = room.min(above.saturating_add(slack));
        }
        let long_len = chains.long.len();
        self.spans.resize_with(long_len, Vec::new);
        let leaves = &self.leaves;
        let build = |start: usize, part: &mut [Vec<Span>]| {
            for (offset, seg) in part.iter_mut().enumerate() {
                let ci = chains.long[start + offset];
                let chain = chains.chains[ci as usize];
                let width = chain.width as usize;
                let need = 2 * width;
                if seg.len() != need {
                    seg.resize(need, PASS);
                }
                let nodes = &chains.nodes[(chain.base + chain.width) as usize..][..width];
                for (slot, &node) in seg[width..].iter_mut().zip(nodes) {
                    *slot = if node == NONE {
                        PASS
                    } else {
                        let l = leaves[node as usize];
                        Span {
                            room: l.room,
                            slack: l.slack,
                            owed: 0,
                        }
                    };
                }
                for i in (1..width).rev() {
                    pull(seg, i);
                }
            }
        };
        if long_len >= 4 && chains.long_spans >= 4096 {
            pool.for_each(&mut self.spans, 1, build);
        } else {
            build(0, &mut self.spans);
        }
    }

    /// 能整份供上就记下来。
    pub(in crate::scheduled::tree) fn grant(
        &mut self,
        chains: &Chains,
        node: usize,
        demand: i64,
    ) -> bool {
        if demand > self.most[node] {
            return false;
        }
        self.route.clear();
        let mut at = node as u32;
        while at != NONE {
            let (chain, place) = chains.place[at as usize];
            let chain = chains.chains[chain as usize];
            self.route.push((chain, place));
            at = chain.above;
        }
        let mut room = FREE;
        for &(chain, place) in self.route.iter().rev() {
            if chain.h_base == NONE {
                if chain.width == 1 {
                    let leaf = self.leaves[chains.nodes[(chain.base + 1) as usize] as usize];
                    room = leaf.room.min(room.saturating_add(leaf.slack));
                } else {
                    for &n in &chains.nodes[chain.leaves(0, place)] {
                        let leaf = self.leaves[n as usize];
                        room = leaf.room.min(room.saturating_add(leaf.slack));
                    }
                }
            } else {
                let seg = &self.spans[chain.h_base as usize];
                room = below(seg, chain.width as usize, place as usize, room);
            }
        }
        if demand > room {
            self.most[node] = room;
            return false;
        }
        let mut less = demand;
        for &(chain, place) in &self.route {
            if chain.h_base == NONE {
                for &n in chains.nodes[chain.leaves(0, place)].iter().rev() {
                    let leaf = &mut self.leaves[n as usize];
                    let used = leaf.slack.min(less);
                    leaf.room -= less;
                    leaf.slack -= used;
                    less -= used;
                    if less == 0 {
                        return true;
                    }
                }
            } else {
                let seg = &mut self.spans[chain.h_base as usize];
                pay(seg, 1, chain.width as usize, place as usize + 1, &mut less);
                if less == 0 {
                    return true;
                }
            }
        }
        true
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
    if owed != 0 {
        for child in [2 * i, 2 * i + 1] {
            spans[child].room -= owed;
            spans[child].owed += owed;
        }
    }
    if count > half {
        pay(spans, 2 * i + 1, half, count - half, less);
    }
    if *less > 0 {
        pay(spans, 2 * i, half, count.min(half), less);
    }
    pull(spans, i);
}
