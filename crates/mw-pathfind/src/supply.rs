//! 供应源分配、接收端选择与库存补货计算。

use std::cmp::Reverse;

/// 可参与供货规划的来源快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    /// 供应源编号。
    pub id: u32,
    /// 路由代价，规划时优先选择更低代价的来源。
    pub cost: u64,
    /// 容器内当前库存量。
    pub have: u32,
    /// 必须保留、不对外提供的保底库存量。
    pub reserve: u32,
    /// 已承诺给其他请求的数量。
    pub committed: u32,
}
/// 可接收货物的目标快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sink {
    /// 接收端编号。
    pub id: u32,
    /// 接收优先级，数值越大越优先。
    pub priority: u32,
    /// 路由代价，同优先级时优先选择更低代价。
    pub cost: u64,
    /// 容器当前剩余可用容量。
    pub room: u32,
    /// 已在途、尚未到达该接收端的数量。
    pub in_flight: u32,
}

/// 按 `(cost, id)` 升序从 `sources` 中分配最多 `need` 数量，返回 `(id, amount)` 列表。
pub fn plan_supply(mut need: u32, sources: &[Source]) -> Vec<(u32, u32)> {
    let mut sorted = sources.to_vec();
    sorted.sort_by_key(|s| (s.cost, s.id));
    let mut out = Vec::new();
    for s in sorted {
        if need == 0 {
            break;
        }
        let amount = need.min(s.have.saturating_sub(s.reserve).saturating_sub(s.committed));
        if amount > 0 {
            out.push((s.id, amount));
            need -= amount
        }
    }
    out
}

/// 选择能容纳 `count` 且按 `(priority 降序, cost 升序, id 升序)` 最优的接收端编号。
pub fn choose_sink(sinks: &[Sink], count: u32) -> Option<u32> {
    sinks
        .iter()
        .filter(|s| sink_room(s.room, s.in_flight) >= count)
        .min_by_key(|s| (Reverse(s.priority), s.cost, s.id))
        .map(|s| s.id)
}
/// 计算扣除现货 `have` 与在途量 `in_flight` 后达到 `target` 所需的补货量。
pub fn maintain_request(target: u32, have: u32, in_flight: u32) -> u32 {
    target.saturating_sub(have).saturating_sub(in_flight)
}
/// 计算扣除在途量 `in_flight` 后接收端实际可再接纳的容量。
pub fn sink_room(room: u32, in_flight: u32) -> u32 {
    room.saturating_sub(in_flight)
}
