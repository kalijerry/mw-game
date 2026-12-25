//! 多连通分量互不相交时的并行瓶颈查找。

use super::super::compact::Branch;
use super::super::NONE;
use super::hunt::{hunt, Query, Spare};
use super::{Found, Scan};
use crate::PageExecutor;

pub(super) fn hunt_parallel(
    roots: &[u32],
    branches: &[Branch],
    flow: &[i64],
    spares_all: &[Vec<Spare>],
    open_all: &[Vec<Query>],
    out: &mut [Option<(usize, u32)>],
    pool: &impl PageExecutor,
) {
    // 各分量互不相交，先收集到各自结果槽再按原 `id` 归并，保证确定性且无需 unsafe。
    let mut results: Vec<Vec<Found>> = (0..roots.len()).map(|_| Vec::new()).collect();
    pool.for_each(&mut results, 1, |idx, slot| {
        let open = &open_all[idx];
        if open.is_empty() {
            return;
        }
        let start = roots[idx] as usize;
        let end = branches[start].end as usize;
        let len = end - start;
        let local_flow = flow[start..end].to_vec();
        let local_branches: Vec<Branch> = branches[start..end]
            .iter()
            .map(|b| Branch {
                parent: if b.parent == NONE {
                    NONE
                } else {
                    b.parent - start as u32
                },
                root: 0,
                end: b.end - start as u32,
                ..*b
            })
            .collect();
        let local_spares: Vec<Spare> = spares_all[idx]
            .iter()
            .map(|s| Spare {
                node: s.node - start,
                ..*s
            })
            .collect();
        let local_open: Vec<Query> = open
            .iter()
            .map(|q| Query {
                node: q.node - start,
                ..*q
            })
            .collect();
        let mut local_out = vec![None; local_open.len()];
        let reindexed: Vec<Query> = local_open
            .iter()
            .enumerate()
            .map(|(i, q)| Query {
                id: i,
                node: q.node,
            })
            .collect();
        let mut scan = Scan::new(&local_branches, &local_flow);
        hunt(&mut scan, 0, len, &local_spares, reindexed, &mut local_out);
        slot[0] = local_open
            .into_iter()
            .zip(local_out)
            .map(|(q, ans)| (q.id, ans))
            .collect();
    });
    for chunk in results {
        for (id, ans) in chunk {
            out[id] = ans;
        }
    }
}
