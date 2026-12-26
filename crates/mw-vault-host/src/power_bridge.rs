//! 库网宿主功率与无线桥接辅助：把 `mw_vault` 的无线覆盖、限电卸载和能量隧道分流接到宿主层。
//!
//! 规则全部使用整数运算，不依赖帧率或墙钟时间；相同输入总是得到相同的分配和卸载顺序。

use mw_vault::federation::NetId;
use mw_vault::power::{shed, Consumer, Supply};
use mw_vault::tunnel::split_power;
use mw_vault::wireless::{
    covered, covered_with_relay, AccessPoint, Area, CrossDimRelay, RelayCoverage, BPS_SCALE,
};
use mw_vault::Cell;

/// 一次隧道分流 + 可选跨维损耗 + 限电卸载的确定性预算结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BudgetPlan {
    /// 选中支路在跨维损耗前分到的原始功率（饱和至 `u32`）。
    pub raw_supply: u32,
    /// 各出口支路按顺序分得的功率（合计不超过输入）。
    pub tunnel_allocations: Vec<u64>,
    /// 计入可选跨维损耗后的有效供给功率。
    pub effective_supply: u32,
    /// 按低优先级顺序卸载后的网络供电状态。
    pub supply_state: Supply,
}

/// 校验玩家是否处于某张网络在线接入点的同维无线覆盖内（最大 48 格）。
pub fn check_wireless_access(points: &[AccessPoint], net: NetId, area: Area, pos: Cell) -> bool {
    covered(points, net, area, pos)
}

/// 校验玩家是否可经同维直连或显式双向跨维中继接入网络，并返回损耗信息。
pub fn check_wireless_access_with_relay(
    points: &[AccessPoint],
    relays: &[CrossDimRelay],
    net: NetId,
    area: Area,
    pos: Cell,
    actor: u64,
) -> Option<RelayCoverage> {
    covered_with_relay(points, relays, net, area, pos, actor)
}

/// 按固定优先级卸载负载：先停普通设备（编号降序），再停保电设备（编号降序），最后停控制器。
pub fn shed_network_power(cores: u32, devices: &[Consumer], supply: u32) -> Supply {
    shed(cores, devices, supply)
}

/// 按出口顺序分配能量隧道功率，合计不超过输入且每个出口不超过其需求。
pub fn allocate_tunnel_power(received: u64, wants: &[u64]) -> Vec<u64> {
    split_power(received, wants)
}

/// 组合隧道分流、可选跨维损耗与限电卸载，得到确定性的单支路供电预算。
pub fn evaluate_power_budget(
    received: u64,
    wants: &[u64],
    branch_index: usize,
    cores: u32,
    devices: &[Consumer],
    relay_loss_bps: Option<u32>,
) -> BudgetPlan {
    let tunnel_allocations = allocate_tunnel_power(received, wants);
    let raw_u64 = tunnel_allocations.get(branch_index).copied().unwrap_or(0);
    let effective_u64 = match relay_loss_bps {
        Some(loss) => {
            let keep = u128::from(BPS_SCALE.saturating_sub(loss));
            ((u128::from(raw_u64) * keep) / u128::from(BPS_SCALE)) as u64
        }
        None => raw_u64,
    };
    let raw_supply = raw_u64.min(u64::from(u32::MAX)) as u32;
    let effective_supply = effective_u64.min(u64::from(u32::MAX)) as u32;
    let supply_state = shed_network_power(cores, devices, effective_supply);
    BudgetPlan {
        raw_supply,
        tunnel_allocations,
        effective_supply,
        supply_state,
    }
}

#[cfg(test)]
mod tests;
