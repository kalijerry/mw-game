//! 供料口与邻接多台机器的位置解析和空闲分单池计算。

use std::collections::{BTreeMap, BTreeSet};

use super::fluids::{port_machine_id, split_machine_id};
use mw_factory_host::FactoryState as Factory;
use mw_vault::card::MachineId;
use mw_vault_site::Providers;
use mw_world::BlockPos;

pub(super) const AROUND: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 供料口挨着的全部物理机器：`(邻面序号, 机器位置, 工厂机器编号)`。
/// 多格机器占满多个邻面时只留第一个面，避免同一台机器被重复分单。
pub(crate) fn neighbors(factory: Option<&Factory>, at: BlockPos) -> Vec<(usize, BlockPos, usize)> {
    let Some(factory) = factory else {
        return Vec::new();
    };
    let machines = &factory.industry.shop.factory.machines;
    let mut seen = BTreeSet::new();
    AROUND
        .iter()
        .enumerate()
        .filter_map(|(i, &d)| {
            let pos = at.offset(d);
            let id = machines.machine_at(pos)?;
            seen.insert(id).then_some((i, pos, id))
        })
        .collect()
}

/// 供料口挨着的第一台机器。
pub(crate) fn neighbor(factory: Option<&Factory>, at: BlockPos) -> Option<BlockPos> {
    neighbors(factory, at).first().map(|&(_, p, _)| p)
}

/// 把一张机器编号还原成物理位置；供料口或目标机器不在时返回 `None`。
pub(crate) fn machine_pos(
    providers: &Providers,
    factory: Option<&Factory>,
    machine: MachineId,
) -> Option<BlockPos> {
    let (port_id, side) = split_machine_id(machine);
    let port = providers.position(port_id)?;
    let machines = &factory?.industry.shop.factory.machines;
    match side {
        Some(i) => {
            let pos = port.offset(AROUND[i]);
            machines.machine_at(pos).map(|_| pos)
        }
        None => neighbor(factory, port),
    }
}

/// 把一张机器编号还原成工厂里的物理机器编号（多格机器各面共享同一个编号）。
pub(crate) fn machine_id(
    providers: &Providers,
    factory: Option<&Factory>,
    machine: MachineId,
) -> Option<usize> {
    let pos = machine_pos(providers, factory, machine)?;
    factory?.industry.shop.factory.machines.machine_at(pos)
}

/// 按当前世界里的机器摆放，构造“供料口编号 → 可用机器编号列表”映射，跳过已被他单占用的物理机器。
pub(crate) fn machine_pools(
    providers: &Providers,
    factory: Option<&Factory>,
    occupied_machines: &BTreeSet<usize>,
) -> BTreeMap<MachineId, Vec<MachineId>> {
    let mut pools = BTreeMap::new();
    for (port, p) in providers.iter() {
        let ids: Vec<MachineId> = neighbors(factory, port)
            .into_iter()
            .filter(|&(_, _, mid)| !occupied_machines.contains(&mid))
            .map(|(side, _, _)| port_machine_id(p.id, side))
            .collect();
        pools.insert(p.id, ids);
    }
    pools
}
