//! 在一棵树上替每处停电找出“最后没拿光的电源”。

use super::super::compact::Branch;
use super::super::NONE;
use super::Scan;

/// 逐个电源试这么多轮还没查完，就改用二分。通常两三轮就够。
const ROUNDS: usize = 6;

/// 还有剩的电源。
#[derive(Clone, Copy)]
pub(super) struct Spare {
    pub(super) rank: usize,
    pub(super) node: usize,
    pub(super) left: i64,
}

/// 要查的一处，`id` 是它在答案里的位置。
#[derive(Clone, Copy)]
pub(super) struct Query {
    pub(super) id: usize,
    pub(super) node: usize,
}

type Answers = [Option<(usize, u32)>];

/// 查 `start..end` 这棵树。`spares` 按次序排列，查之前 `left` 里不能有这棵树的电。
pub(super) fn hunt(
    scan: &mut Scan,
    start: usize,
    end: usize,
    mut spares: &[Spare],
    mut open: Vec<Query>,
    out: &mut Answers,
) {
    if open.is_empty() {
        return;
    }
    fill(scan, spares, 1);
    let mut total = sum(spares);
    for _ in 0..ROUNDS {
        let Some((last, rest)) = spares.split_last() else {
            return;
        };
        scan.gather(start, end);
        open.retain(|q| scan.reach(q.node) < total);
        if open.is_empty() {
            return;
        }
        scan.spread(start, end, last.node);
        open.retain(|&q| !name(scan, q, last.rank, out));
        if open.is_empty() {
            return;
        }
        scan.left[last.node] -= last.left;
        total -= last.left;
        spares = rest;
    }
    Pruned::new(scan, start, end, spares, open).bisect(out);
}

/// 裁掉既没有剩余的电、也没有要查的地方的枝。那里汇不出电，也不挡谁的路，
/// 裁掉不改答案；树大而要查的少时，二分的每一步就便宜得多。
struct Pruned {
    branches: Vec<Branch>,
    flow: Vec<i64>,
    spares: Vec<Spare>,
    open: Vec<Query>,
}

impl Pruned {
    fn new(scan: &Scan, start: usize, end: usize, spares: &[Spare], open: Vec<Query>) -> Self {
        // 先记要不要留，再改记留下来的编号。
        let mut index = vec![NONE; end - start];
        let nodes = spares.iter().map(|s| s.node);
        for node in nodes.chain(open.iter().map(|q| q.node)).chain([start]) {
            index[node - start] = 0;
        }
        for at in (start + 1..end).rev() {
            if index[at - start] != NONE {
                index[scan.branches[at].parent as usize - start] = 0;
            }
        }
        let mut branches: Vec<Branch> = Vec::new();
        let mut flow = Vec::new();
        for at in start..end {
            if index[at - start] == NONE {
                continue;
            }
            let b = scan.branches[at];
            index[at - start] = branches.len() as u32;
            branches.push(Branch {
                parent: match b.parent {
                    NONE => NONE,
                    parent => index[parent as usize - start],
                },
                root: 0,
                end: branches.len() as u32 + 1,
                ..b
            });
            flow.push(scan.flow[at]);
        }
        for at in (1..branches.len()).rev() {
            let (parent, end) = (branches[at].parent as usize, branches[at].end);
            branches[parent].end = branches[parent].end.max(end);
        }
        let place = |node: usize| index[node - start] as usize;
        let spares = spares.iter().map(|s| Spare {
            node: place(s.node),
            ..*s
        });
        let open = open.into_iter().map(|q| Query {
            node: place(q.node),
            ..q
        });
        Self {
            spares: spares.collect(),
            open: open.collect(),
            branches,
            flow,
        }
    }

    /// 前几个电源留下拿不到的电，只会随电源变多而变多。
    /// 所以“最后没拿光的”就是让它涨到最终数目的那个，可以二分。
    fn bisect(self, out: &mut Answers) {
        let (spares, end) = (self.spares.as_slice(), self.branches.len());
        let mut scan = Scan::new(&self.branches, &self.flow);
        fill(&mut scan, spares, 1);
        scan.gather(0, end);
        let total = sum(spares);
        let short = self
            .open
            .into_iter()
            .map(|q| (q, total - scan.reach(q.node)));
        let short: Vec<_> = short.filter(|&(_, lost)| lost > 0).collect();
        let mut filled = spares.len();
        let mut stack = vec![(0, spares.len(), short)];
        while let Some((low, high, group)) = stack.pop() {
            if group.is_empty() {
                continue;
            }
            let single = high - low == 1;
            let want = if single { high } else { (low + high) / 2 };
            if want > filled {
                fill(&mut scan, &spares[filled..want], 1);
            } else {
                fill(&mut scan, &spares[want..filled], -1);
            }
            filled = want;
            scan.gather(0, end);
            if single {
                scan.spread(0, end, spares[low].node);
                for (q, _) in group {
                    name(&scan, q, spares[low].rank, out);
                }
                continue;
            }
            let total = sum(&spares[..want]);
            let (early, late) = group
                .into_iter()
                .partition(|&(q, lost)| total - scan.reach(q.node) == lost);
            stack.push((low, want, early));
            stack.push((want, high, late));
        }
    }
}

fn sum(spares: &[Spare]) -> i64 {
    spares.iter().map(|s| s.left).sum()
}

/// 把这几个电源剩下的电记上（`sign` 为 1）或去掉（为 -1）。
fn fill(scan: &mut Scan, spares: &[Spare], sign: i64) {
    for s in spares {
        scan.left[s.node] += sign * s.left;
    }
}

/// 刚查过次序为 `rank` 的电源：这一处拿不光它就记下原因。
fn name(scan: &Scan, q: Query, rank: usize, out: &mut Answers) -> bool {
    let path = scan.path[q.node];
    if path.over {
        out[q.id] = Some((rank, path.cut));
    }
    path.over
}
