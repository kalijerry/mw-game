//! 名单已定时的整套结果：各电源出多少、电缆走多少、储能收多少，以及停电的卡在哪里。

use super::causes::{causes, CausesScratch};
use super::direct::{draw, DirectScratch};
use super::Tree;
use crate::{AllocInput, Allocation, PageExecutor, Wait};

/// [`Tree::solve_served`] 可跨步复用的临时缓冲。
#[derive(Default)]
pub(in crate::scheduled) struct ServedScratch {
    direct: DirectScratch,
    causes: CausesScratch,
    flow: Vec<i64>,
    asked: Vec<usize>,
}

impl Tree {
    /// 一次供上 `served` 记下的各节点申请之和，不占端口额度，再查出 `asked` 里每个电网节点
    /// 还想用电时各卡在哪里。`served` 须出自 [`Self::grants`]，`asked` 须是它判定供不上的。
    /// 不支持多端口储能。
    pub(in crate::scheduled) fn solve_served(
        &self,
        input: &AllocInput,
        served: &[i64],
        asked: &[usize],
        scratch: &mut ServedScratch,
        out: &mut Allocation,
        pool: &impl PageExecutor,
    ) -> Option<Vec<Wait>> {
        let mut supplies = self.offers(input)?;
        clear_flows(out, input);
        for s in &mut supplies {
            s.node = self.place(s.node);
            *out.output(s.terminal) = s.left;
        }
        draw(
            &self.compact,
            &mut supplies,
            served,
            &mut scratch.direct,
            &mut scratch.flow,
        )?;
        for s in &supplies {
            *out.output(s.terminal) -= s.left;
        }
        let mut active = self.active(&supplies);
        scratch.asked.clear();
        scratch
            .asked
            .extend(asked.iter().map(|&node| self.place(node)));
        let found = causes(
            &self.compact,
            &scratch.flow,
            &supplies,
            &scratch.asked,
            &mut scratch.causes,
            pool,
        );
        let waits = (scratch.asked.iter().zip(found))
            .map(|(&node, cause)| {
                let cause = cause.map(|(rank, edge)| (rank, Wait::Link(edge as usize)));
                active.wait(self.compact.branches[node].root as usize, cause)
            })
            .collect();
        for f in &mut scratch.flow {
            *f = f.abs();
        }
        let used = std::mem::take(&mut scratch.flow);
        let used = self.finish_reuse(input, &mut supplies, used, out);
        scratch.flow = used;
        Some(waits)
    }
}

fn clear_flows(out: &mut Allocation, input: &AllocInput) {
    out.loads.clear();
    let zero = |v: &mut Vec<u64>, n: usize| {
        if v.len() != n {
            v.clear();
            v.resize(n, 0);
        } else {
            v.fill(0);
        }
    };
    zero(&mut out.source_out, input.spec.sources.len());
    zero(&mut out.store_out, input.spec.stores.len());
    zero(&mut out.store_in, input.spec.stores.len());
}
