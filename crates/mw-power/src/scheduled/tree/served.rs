//! 名单已定时的整套结果：各电源出多少、电缆走多少、储能收多少，以及停电的卡在哪里。

use super::causes::{causes, CausesScratch};
use super::direct::{draw, DirectScratch};
use super::dispatch::blank;
use super::Tree;
use crate::{AllocInput, Allocation, Wait};

/// [`Tree::solve_served`] 可跨步复用的临时缓冲。
#[derive(Default)]
pub(in crate::scheduled) struct ServedScratch {
    direct: DirectScratch,
    causes: CausesScratch,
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
    ) -> Option<(Allocation, Vec<Wait>)> {
        let mut supplies = self.offers(input)?;
        let mut out = blank(input);
        for s in &mut supplies {
            s.node = self.place(s.node);
            *out.output(s.terminal) = s.left;
        }
        let flow = draw(&self.compact, &mut supplies, served, &mut scratch.direct)?;
        for s in &supplies {
            *out.output(s.terminal) -= s.left;
        }
        let mut active = self.active(&supplies);
        let asked: Vec<_> = asked.iter().map(|&node| self.place(node)).collect();
        let found = causes(&self.compact, &flow, &supplies, &asked, &mut scratch.causes);
        let waits = (asked.iter().zip(found))
            .map(|(&node, cause)| {
                let cause = cause.map(|(rank, edge)| (rank, Wait::Link(edge as usize)));
                active.wait(self.compact.branches[node].root as usize, cause)
            })
            .collect();
        let used = flow.into_iter().map(i64::abs).collect();
        self.finish(input, &mut supplies, used, &mut out);
        Some((out, waits))
    }
}
