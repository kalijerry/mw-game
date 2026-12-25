//! The wiring tree with plain cable runs folded away. A run has no branch and no
//! terminal, so every cable on it always carries the same flow. One edge with
//! the tightest capacity stands for it, and remembers which cable to blame.

use super::split::Split;
use super::NONE;
use crate::{PageExecutor, Power};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::OnceLock;

/// Flows and capacities are signed 64-bit. Totals up to this fit without overflow,
/// and a capacity clamped to twice as much can never be what limits a draw.
pub(super) const MAX_TOTAL: Power = 1 << 60;

/// Nodes in depth-first order, so each subtree is the interval up to `end`.
#[derive(Clone, Copy)]
pub(super) struct Branch {
    pub(super) capacity: i64,
    pub(super) parent: u32,
    pub(super) root: u32,
    pub(super) end: u32,
    /// The tightest cable of the run nearest to this node, and nearest to the
    /// parent. A search from a load blames the cable it reaches first.
    pub(super) low_edge: u32,
    pub(super) high_edge: u32,
}

/// One node of the full tree, in depth-first order.
#[derive(Clone, Copy)]
pub(super) struct Wire {
    pub(super) parent: u32,
    pub(super) end: u32,
    pub(super) edge: u32,
    pub(super) children: u32,
    pub(super) capacity: Power,
}

#[derive(Default)]
pub(super) struct Compact {
    /// Full depth-first number to folded number, [`NONE`] inside a run.
    pub(super) index: Vec<u32>,
    pub(super) branches: Vec<Branch>,
    /// First node of each component.
    pub(super) roots: Vec<u32>,
    /// The folded edge each link belongs to. [`NONE`] for links out of service.
    pub(super) owner: Vec<AtomicU32>,
    /// 供并行自底向上汇总复用的森林拆分缓存。
    split: OnceLock<Option<Split>>,
}

impl Compact {
    /// Fold every node with one child that is not in `pinned`, reusing buffers.
    pub(super) fn rebuild(
        &mut self,
        wires: &[Wire],
        pinned: &[AtomicBool],
        links: usize,
        before: &mut Vec<u32>,
        pool: &impl PageExecutor,
    ) {
        self.index.clear();
        self.index.resize(wires.len(), NONE);
        before.clear();
        before.reserve((wires.len() + 1).saturating_sub(before.capacity()));
        self.roots.clear();
        let mut kept = 0u32;
        for (at, wire) in wires.iter().enumerate() {
            before.push(kept);
            if pinned[at].load(Ordering::Relaxed) || wire.children != 1 || wire.parent == NONE {
                self.index[at] = kept;
                if wire.parent == NONE {
                    self.roots.push(kept);
                }
                kept += 1;
            }
        }
        before.push(kept);
        let kept_len = kept as usize;
        self.owner.resize_with(links, || AtomicU32::new(NONE));
        self.owner.truncate(links);
        if links >= 8192 {
            pool.for_each(&mut self.owner, 2048, |_, chunk| {
                for slot in chunk {
                    *slot.get_mut() = NONE;
                }
            });
        } else {
            for slot in &mut self.owner {
                *slot.get_mut() = NONE;
            }
        }
        let dummy = Branch {
            capacity: 0,
            parent: NONE,
            root: 0,
            end: 0,
            low_edge: NONE,
            high_edge: NONE,
        };
        self.branches.resize(kept_len, dummy);
        if wires.len() >= 16_384 {
            let index = &self.index;
            let roots = &self.roots;
            let owner = &self.owner;
            // 用 kept 节点回填，每个 kept 槽位与它向上折叠的一串边都互斥唯一。
            let mut kept_at = vec![0u32; kept_len];
            for (at, &id) in index.iter().enumerate() {
                if id != NONE {
                    kept_at[id as usize] = at as u32;
                }
            }
            pool.for_each(&mut self.branches, 1024, |base, chunk| {
                for (off, dst) in chunk.iter_mut().enumerate() {
                    let id = (base + off) as u32;
                    let at = kept_at[base + off] as usize;
                    let wire = wires[at];
                    *dst = fold_branch(id, wire, wires, index, roots, before, owner);
                }
            });
        } else {
            for (at, &wire) in wires.iter().enumerate() {
                let id = self.index[at];
                if id == NONE {
                    continue;
                }
                self.branches[id as usize] = fold_branch(
                    id,
                    wire,
                    wires,
                    &self.index,
                    &self.roots,
                    before,
                    &self.owner,
                );
            }
        }
        self.split = OnceLock::new();
    }

    /// 懒建并返回适合并行自底向上汇总的子树拆分。
    pub(super) fn split(&self) -> Option<&Split> {
        self.split
            .get_or_init(|| {
                let n = self.branches.len();
                if n < 8192 {
                    return None;
                }
                let min_size = (n / 32).clamp(256, 4096);
                Split::build(&self.branches, &self.roots, min_size)
            })
            .as_ref()
    }
}

fn fold_branch(
    id: u32,
    wire: Wire,
    wires: &[Wire],
    index: &[u32],
    roots: &[u32],
    before: &[u32],
    owner: &[AtomicU32],
) -> Branch {
    let root = if roots.len() == 1 {
        0
    } else {
        roots.partition_point(|&r| r <= id).saturating_sub(1) as u32
    };
    let mut b = Branch {
        capacity: 0,
        parent: NONE,
        root,
        end: before[wire.end as usize],
        low_edge: NONE,
        high_edge: NONE,
    };
    let mut tightest = Power::MAX;
    let mut up = wire;
    while up.parent != NONE {
        owner[up.edge as usize].store(id, Ordering::Relaxed);
        if b.low_edge == NONE || up.capacity < tightest {
            tightest = up.capacity;
            b.low_edge = up.edge;
        }
        if up.capacity == tightest {
            b.high_edge = up.edge;
        }
        b.parent = index[up.parent as usize];
        if b.parent != NONE {
            break;
        }
        up = wires[up.parent as usize];
    }
    if b.parent != NONE {
        b.capacity = tightest.min(2 * MAX_TOTAL) as i64;
    }
    b
}
