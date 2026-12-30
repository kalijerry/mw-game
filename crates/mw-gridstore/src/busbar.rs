//! 母线容量、端站上限与多批请求按序分配结算。
use crate::{port_cap, Units};
/// 单段母线的最大允许格数。
pub const BUSBAR_SEGMENT_MAX: u32 = 64;

/// 返回母线级别（1 至 3）对应的容量（单位/秒），其他级别返回 0。
pub fn busbar_capacity(level: u8) -> Units {
    match level {
        1 => 3000,
        2 => 30000,
        3 => 300000,
        _ => 0,
    }
}
/// 返回母线级别（1 至 3）对应的解锁能级，其他级别返回 0。
pub fn busbar_unlock_tier(level: u8) -> u8 {
    match level {
        1 => 4,
        2 => 6,
        3 => 7,
        _ => 0,
    }
}
/// 返回指定能级母线端站的接口上限（宽度 4）。
pub fn terminal_cap(tier: u8) -> Units {
    port_cap(tier, 4)
}

/// 母线单次分配结算结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BusResult {
    /// 与输入需求一一对应的实授功率；无法整批放行的项为 0。
    pub granted: Vec<Units>,
    /// 本次合计占用的母线功率。
    pub bus_used: Units,
    /// 若存在被拒批次，记录受限环节。
    pub limit: BusLimit,
}
/// 母线流量受限的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusLimit {
    /// 所有需求均已放行。
    None,
    /// 受 A 端站容量限制。
    TerminalA,
    /// 受 B 端站容量限制。
    TerminalB,
    /// 受母线本体容量限制。
    Bus,
}

/// 按输入顺序对需求做整批放行结算，总上限取 A 端站、B 端站和母线容量的最小值。
pub fn bus_flow(a_terminal: Units, b_terminal: Units, bus: Units, demand: &[Units]) -> BusResult {
    let cap = a_terminal.min(b_terminal).min(bus);
    let mut bus_used = 0;
    let mut limit = BusLimit::None;
    let granted = demand
        .iter()
        .map(|&batch| {
            if batch <= cap - bus_used {
                bus_used += batch;
                batch
            } else {
                limit = if cap == a_terminal {
                    BusLimit::TerminalA
                } else if cap == b_terminal {
                    BusLimit::TerminalB
                } else {
                    BusLimit::Bus
                };
                0
            }
        })
        .collect();
    BusResult {
        granted,
        bus_used,
        limit,
    }
}
