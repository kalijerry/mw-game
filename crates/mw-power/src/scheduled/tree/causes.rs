//! 名单上的都分完之后，一次查清每处停电各卡在哪里。
//!
//! 按定义，是让那里按次序去拿剩下的电，看次序最后的那个没拿光的电源：路上离用电处
//! 最近的满载电缆就是瓶颈；全都拿光了还不够，就是发电不足。逐处照做要在树上来回走很多遍。
//!
//! 往用电处送电时每段电缆只有一个方向，所以某段会不会满，只看它背后最多能汇来多少电，
//! 与用电处是谁无关，全树扫两遍就都知道。再从那个电源出发往外传一遍，
//! 每处记下路上最近的满载电缆。把它拿光了的那些地方，去掉这个电源再来一轮。

use super::compact::{Branch, Compact};
use super::dispatch::Supply;
use super::NONE;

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

impl Scan<'_> {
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

/// 逐个电源试这么多轮还没查完，就改用二分。通常两三轮就够。
const ROUNDS: usize = 6;

/// 一棵树上的查询。
struct Hunt<'a, 'b> {
    scan: Scan<'a>,
    supplies: &'b [Supply],
    asked: &'b [usize],
    out: Vec<Option<(usize, u32)>>,
}

impl Hunt<'_, '_> {
    /// `ranks` 是这棵树上还有剩的电源，都已记在 `left` 里；`open` 是要查的那几处。
    fn tree(&mut self, start: usize, end: usize, ranks: &[usize], mut open: Vec<usize>) {
        let mut count = ranks.len();
        let mut total = self.total(ranks);
        for _ in 0..ROUNDS {
            if open.is_empty() || count == 0 {
                return;
            }
            self.scan.gather(start, end);
            open.retain(|&i| self.scan.reach(self.asked[i]) < total);
            self.scan
                .spread(start, end, self.supplies[ranks[count - 1]].node);
            open.retain(|&i| !self.name(i, ranks[count - 1]));
            count -= 1;
            total -= self.fill(&ranks[count..count + 1], -1);
        }
        if open.is_empty() || count == 0 {
            return;
        }
        // 前几个电源留下拿不到的电，只会随电源变多而变多。
        // 所以“最后没拿光的”就是让它涨到最终数目的那个，可以二分。
        self.scan.gather(start, end);
        let lost = |hunt: &Self, i: usize, total: i64| total - hunt.scan.reach(hunt.asked[i]);
        let mut all: Vec<_> = open.iter().map(|&i| (i, lost(self, i, total))).collect();
        all.retain(|&(_, lost)| lost > 0);
        let mut filled = count;
        let mut stack = vec![(0, count, all)];
        while let Some((low, high, group)) = stack.pop() {
            if group.is_empty() {
                continue;
            }
            let single = high - low == 1;
            let want = if single { high } else { (low + high) / 2 };
            if want > filled {
                self.fill(&ranks[filled..want], 1);
            } else {
                self.fill(&ranks[want..filled], -1);
            }
            filled = want;
            self.scan.gather(start, end);
            if single {
                self.scan.spread(start, end, self.supplies[ranks[low]].node);
                for (i, _) in group {
                    self.name(i, ranks[low]);
                }
                continue;
            }
            let total = self.total(&ranks[..want]);
            let (early, late) = group
                .into_iter()
                .partition(|&(i, all)| lost(self, i, total) == all);
            stack.push((low, want, early));
            stack.push((want, high, late));
        }
    }

    fn total(&self, ranks: &[usize]) -> i64 {
        ranks.iter().map(|&r| self.supplies[r].left as i64).sum()
    }

    /// 把这几个电源剩下的电记上（`sign` 为 1）或去掉（为 -1），返回总数。
    fn fill(&mut self, ranks: &[usize], sign: i64) -> i64 {
        for &rank in ranks {
            let s = &self.supplies[rank];
            self.scan.left[s.node] += sign * s.left as i64;
        }
        self.total(ranks)
    }

    /// 刚查过次序为 `rank` 的电源：第 `i` 处拿不光它就记下原因。
    fn name(&mut self, i: usize, rank: usize) -> bool {
        let path = self.scan.path[self.asked[i]];
        if path.over {
            self.out[i] = Some((rank, path.cut));
        }
        path.over
    }
}

/// 对 `asked` 里的每个节点，给出最后没拿光的电源次序和卡住它的电缆；都拿光了为 `None`。
/// `flow` 是每段电缆现在的流量，送进子树为正。`supplies` 按次序排列。
pub(super) fn causes(
    compact: &Compact,
    flow: &[i64],
    supplies: &[Supply],
    asked: &[usize],
) -> Vec<Option<(usize, u32)>> {
    let branches = compact.branches.as_slice();
    let root = |node: usize| branches[node].root as usize;
    let mut hunt = Hunt {
        scan: Scan {
            branches,
            flow,
            left: vec![0; branches.len()],
            inside: vec![0; branches.len()],
            outside: vec![0; branches.len()],
            path: vec![CLEAR; branches.len()],
        },
        supplies,
        asked,
        out: vec![None; asked.len()],
    };
    let mut ranks = vec![Vec::new(); compact.roots.len()];
    for (rank, s) in supplies.iter().enumerate().filter(|(_, s)| s.left != 0) {
        hunt.scan.left[s.node] += s.left as i64;
        ranks[root(s.node)].push(rank);
    }
    let mut open = vec![Vec::new(); compact.roots.len()];
    for (i, &node) in asked.iter().enumerate() {
        open[root(node)].push(i);
    }
    for ((&start, ranks), open) in compact.roots.iter().zip(ranks).zip(open) {
        let end = branches[start as usize].end as usize;
        hunt.tree(start as usize, end, &ranks, open);
    }
    hunt.out
}
