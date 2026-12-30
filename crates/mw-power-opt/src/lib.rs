//! 电网整数调度，支持分组和电量均衡。
//!
//! Integer grid dispatch with optional peer groups and level sharing.
//! A solve owns all reservations. No grid or previous dispatch is mutated.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod accept;
mod charge;
mod check;
mod cost;
mod feasible;
mod flow;
mod options;
mod split;

pub use check::{check_allocation, Violation};
pub use options::*;

use flow::Network;
use mw_power::{AllocInput, Allocation, Allocator, LoadResult, TermStatus, Wait};

/// 整数电网优化分配器，支持负载分组、同级供电均衡和最小线流路由。
#[derive(Clone, Debug, Default)]
pub struct OptAllocator {
    /// 分配器使用的调度配置。
    pub opts: Options,
}

impl OptAllocator {
    /// 使用给定配置创建分配器。
    pub fn new(opts: Options) -> Self {
        Self { opts }
    }

    /// 校验输入与配置后执行完整调度，返回公开分配结果和有向链路流量。
    ///
    /// 若提供了提示出力（或无供电端但提供了提示负载），会与无提示参考解比较
    /// 切换与出力变化代价，更差或在平局中多保留了参考解舍弃的提示负载时改用参考解。
    pub fn solve(&self, input: &AllocInput) -> Result<Detailed, OptError> {
        validate(input, &self.opts)?;
        let net = Network::new(input);
        let mut allocation = reservations(input, &net, &self.opts);
        let hint = &self.opts.hint;
        if !hint.source_out.is_empty()
            || (input.spec.sources.is_empty() && !hint.granted.is_empty())
        {
            let fresh = Options {
                hint: Hint::default(),
                ..self.opts.clone()
            };
            let reference = reservations(input, &net, &fresh);
            if split::more_switches(hint, &allocation, &reference) {
                allocation = reference;
            }
        }
        let link_flow = cost::route(input, &net, &allocation)?;
        allocation.link_used = link_flow.iter().map(|f| f.unsigned_abs()).collect();
        Ok(Detailed {
            allocation,
            link_flow,
        })
    }
}

fn reservations(input: &AllocInput, net: &Network, opts: &Options) -> Allocation {
    let mut state = accept::select(input, net, opts);
    if opts.sharing == SupplySharing::Level {
        split::level(net, &mut state, &opts.hint);
    }
    // Reserve charging against the already approved paths. Reoptimizing
    // the signed meter readings must never change a terminal reservation.
    state.charge(input, net)
}

impl Allocator for OptAllocator {
    fn allocate(&self, input: &AllocInput) -> Allocation {
        self.solve(input)
            .or_else(|_| Self::default().solve(input))
            .map(|d| d.allocation)
            .unwrap_or_else(|_| unavailable(input))
    }
}

// Even a structurally invalid public AllocInput must not panic or produce a
// short output vector that would break Grid::advance.
fn unavailable(input: &AllocInput) -> Allocation {
    Allocation {
        loads: input
            .loads
            .iter()
            .map(|l| LoadResult {
                id: l.id,
                granted: 0,
                wait: Wait::Status(TermStatus::NoSupply),
            })
            .collect(),
        source_out: vec![0; input.spec.sources.len()],
        store_in: vec![0; input.spec.stores.len()],
        store_out: vec![0; input.spec.stores.len()],
        link_used: vec![0; input.spec.links.len()],
    }
}
