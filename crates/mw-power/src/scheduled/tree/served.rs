//! 名单已定时的整套结果：各电源出多少、电缆走多少、储能收多少，以及停电的卡在哪里。

use super::causes::{causes, CausesScratch};
use super::direct::{draw, DirectScratch};
use super::dispatch::{blank_into, Supply};
use super::Tree;
use crate::{AllocInput, Allocation, PageExecutor, Wait};

/// [`Tree::solve_served`] 可跨步复用的临时缓冲。
#[derive(Default)]
pub(in crate::scheduled) struct ServedScratch {
    direct: DirectScratch,
    causes: CausesScratch,
    supplies: Vec<Supply>,
    asked: Vec<usize>,
}

impl Tree {
    /// 一次供上 `served` 记下的各节点申请之和，不占端口额度，再查出 `asked` 里每个电网节点
    /// 还想用电时各卡在哪里。`served` 须出自 [`Self::grants`]，`asked` 须是它判定供不上的。
    /// 不支持多端口储能。
    #[allow(clippy::too_many_arguments)]
    pub(in crate::scheduled) fn solve_served(
        &self,
        input: &AllocInput,
        served: &[i64],
        asked: &[usize],
        scratch: &mut ServedScratch,
        out: &mut Allocation,
        pool: &impl PageExecutor,
    ) -> Option<Vec<Wait>> {
        self.offers_into(input, &mut scratch.supplies)?;
        blank_into(input, out);
        for s in &mut scratch.supplies {
            s.node = self.place(s.node);
            *out.output(s.terminal) = s.left;
        }
        draw(
            &self.compact,
            &mut scratch.supplies,
            served,
            &mut scratch.direct,
            pool,
        )?;
        for s in &scratch.supplies {
            *out.output(s.terminal) -= s.left;
        }
        let waits = if asked.is_empty() {
            Vec::new()
        } else {
            let mut active = self.active(&scratch.supplies);
            scratch.asked.clear();
            scratch
                .asked
                .extend(asked.iter().map(|&node| self.place(node)));
            let found = causes(
                &self.compact,
                &scratch.direct.flow,
                &scratch.supplies,
                &scratch.asked,
                &mut scratch.causes,
            );
            scratch
                .asked
                .iter()
                .zip(found)
                .map(|(&node, cause)| {
                    let cause = cause.map(|(rank, edge)| (rank, Wait::Link(edge as usize)));
                    active.wait(self.compact.branches[node].root as usize, cause)
                })
                .collect()
        };
        for v in &mut scratch.direct.flow {
            *v = v.abs();
        }
        self.finish_slice(
            input,
            &mut scratch.supplies,
            &mut scratch.direct.flow,
            out,
            pool,
        );
        Some(waits)
    }
}
