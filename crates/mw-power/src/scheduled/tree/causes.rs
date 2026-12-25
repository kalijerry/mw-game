//! 名单上的都分完之后，一次查清每处停电各卡在哪里。
//!
//! 按定义，是让那里按次序去拿剩下的电，看次序最后的那个没拿光的电源：路上离用电处
//! 最近的满载电缆就是瓶颈；全都拿光了还不够，就是发电不足。逐处照做要在树上来回走很多遍。
//!
//! 往用电处送电时每段电缆只有一个方向，所以某段会不会满，只看它背后最多能汇来多少电，
//! 与用电处是谁无关，全树扫两遍就都知道。再从那个电源出发往外传一遍，
//! 每处记下路上最近的满载电缆。把它拿光了的那些地方，去掉这个电源再来一轮。

mod hunt;
mod parallel;

use super::compact::{Branch, Compact};
use super::dispatch::Supply;
use super::NONE;
use crate::PageExecutor;
use hunt::{hunt, Query, Spare};
use parallel::hunt_parallel;

/// 一段电缆背后能汇来的电，与它还能走多少。
#[derive(Clone, Copy, PartialEq, Eq)]
enum Load {
    Open,
    /// 恰好用满，没有多出来的。
    Full,
    Over,
}

impl Load {
    fn of(behind: i64, room: i64) -> Self {
        match behind.cmp(&room) {
            std::cmp::Ordering::Less => Self::Open,
            std::cmp::Ordering::Equal => Self::Full,
            std::cmp::Ordering::Greater => Self::Over,
        }
    }
}

/// 从某处去拿一个电源，路上的情形。
#[derive(Clone, Copy)]
struct Path {
    /// 最近的满载电缆。
    cut: u32,
    /// 路上有电缆装不下，所以拿不光。
    over: bool,
}

const CLEAR: Path = Path {
    cut: NONE,
    over: false,
};

impl Path {
    fn then(self, load: Load, edge: u32) -> Self {
        Self {
            cut: if load == Load::Open { self.cut } else { edge },
            over: self.over || load == Load::Over,
        }
    }
}

/// [`causes`] 可跨步复用的工作缓冲。
#[derive(Default)]
pub(super) struct CausesScratch {
    left: Vec<i64>,
    inside: Vec<i64>,
    outside: Vec<i64>,
    path: Vec<Path>,
    spares: Vec<Vec<Spare>>,
    open: Vec<Vec<Query>>,
}

struct Scan<'a> {
    branches: &'a [Branch],
    flow: &'a [i64],
    /// 每个节点上剩下的电。
    left: Vec<i64>,
    /// 每片子树能在它的根上汇出多少；子树外能在上游节点上汇出多少。
    inside: Vec<i64>,
    outside: Vec<i64>,
    path: Vec<Path>,
}

impl<'a> Scan<'a> {
    fn new(branches: &'a [Branch], flow: &'a [i64]) -> Self {
        Self {
            branches,
            flow,
            left: vec![0; branches.len()],
            inside: vec![0; branches.len()],
            outside: vec![0; branches.len()],
            path: vec![CLEAR; branches.len()],
        }
    }

    fn reuse(branches: &'a [Branch], flow: &'a [i64], scratch: &mut CausesScratch) -> Self {
        let n = branches.len();
        scratch.left.clear();
        scratch.left.resize(n, 0);
        scratch.inside.clear();
        scratch.inside.resize(n, 0);
        scratch.outside.clear();
        scratch.outside.resize(n, 0);
        scratch.path.clear();
        scratch.path.resize(n, CLEAR);
        Self {
            branches,
            flow,
            left: std::mem::take(&mut scratch.left),
            inside: std::mem::take(&mut scratch.inside),
            outside: std::mem::take(&mut scratch.outside),
            path: std::mem::take(&mut scratch.path),
        }
    }

    fn return_to(self, scratch: &mut CausesScratch) {
        scratch.left = self.left;
        scratch.inside = self.inside;
        scratch.outside = self.outside;
        scratch.path = self.path;
    }

    fn down(&self, at: usize) -> i64 {
        self.branches[at].capacity + self.flow[at]
    }

    fn up(&self, at: usize) -> i64 {
        self.branches[at].capacity - self.flow[at]
    }

    /// 汇总从 `root` 起、到 `end` 为止的一棵树。
    fn gather(&mut self, root: usize, end: usize) {
        self.inside[root..end].copy_from_slice(&self.left[root..end]);
        for at in (root + 1..end).rev() {
            let parent = self.branches[at].parent as usize;
            self.inside[parent] += self.inside[at].min(self.down(at));
        }
        self.outside[root] = 0;
        for at in root + 1..end {
            let parent = self.branches[at].parent as usize;
            let above = match parent == root {
                true => 0,
                false => self.outside[parent].min(self.up(parent)),
            };
            self.outside[at] = above + self.inside[parent] - self.inside[at].min(self.down(at));
        }
    }

    /// 在 `at` 最多能拿到多少。
    fn reach(&self, at: usize) -> i64 {
        match self.branches[at].parent {
            NONE => self.inside[at],
            _ => self.inside[at] + self.outside[at].min(self.up(at)),
        }
    }

    /// 从各处到 `source` 的路。
    fn spread(&mut self, root: usize, end: usize, source: usize) {
        self.path[source] = CLEAR;
        let mut at = source;
        while at != root {
            let b = &self.branches[at];
            let load = Load::of(self.inside[at], self.down(at));
            self.path[b.parent as usize] = self.path[at].then(load, b.high_edge);
            at = b.parent as usize;
        }
        for at in root + 1..end {
            let b = &self.branches[at];
            if (at..b.end as usize).contains(&source) {
                continue;
            }
            let load = Load::of(self.outside[at], self.up(at));
            self.path[at] = self.path[b.parent as usize].then(load, b.low_edge);
        }
    }
}

type Found = (usize, Option<(usize, u32)>);

/// 对 `asked` 里的每个节点，给出最后没拿光的电源次序和卡住它的电缆；都拿光了为 `None`。
/// `flow` 是每段电缆现在的流量，送进子树为正。`supplies` 按次序排列。
pub(super) fn causes(
    compact: &Compact,
    flow: &[i64],
    supplies: &[Supply],
    asked: &[usize],
    scratch: &mut CausesScratch,
    pool: &impl PageExecutor,
) -> Vec<Option<(usize, u32)>> {
    if asked.is_empty() {
        return Vec::new();
    }
    let branches = compact.branches.as_slice();
    let root = |node: usize| branches[node].root as usize;
    let roots = compact.roots.len();
    scratch.spares.resize_with(roots, Vec::new);
    scratch.open.resize_with(roots, Vec::new);
    for list in &mut scratch.spares[..roots] {
        list.clear();
    }
    for list in &mut scratch.open[..roots] {
        list.clear();
    }
    for (rank, s) in supplies.iter().enumerate().filter(|(_, s)| s.left != 0) {
        scratch.spares[root(s.node)].push(Spare {
            rank,
            node: s.node,
            left: s.left as i64,
        });
    }
    for (id, &node) in asked.iter().enumerate() {
        scratch.open[root(node)].push(Query { id, node });
    }
    let mut out = vec![None; asked.len()];
    let active_roots = scratch.open[..roots]
        .iter()
        .filter(|list| !list.is_empty())
        .count();
    if active_roots >= 2 && branches.len() >= 4096 {
        hunt_parallel(
            &compact.roots,
            branches,
            flow,
            &scratch.spares[..roots],
            &scratch.open[..roots],
            &mut out,
            pool,
        );
        return out;
    }
    let mut scan = Scan::reuse(branches, flow, scratch);
    for (idx, &start) in compact.roots.iter().enumerate() {
        let open = std::mem::take(&mut scratch.open[idx]);
        if !open.is_empty() {
            let end = branches[start as usize].end as usize;
            hunt(
                &mut scan,
                start as usize,
                end,
                &scratch.spares[idx],
                open,
                &mut out,
            );
        }
    }
    scan.return_to(scratch);
    out
}
