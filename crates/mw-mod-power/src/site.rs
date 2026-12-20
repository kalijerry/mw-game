//! 方块变化、供电与电池的共用入口。现场使用宿主的工厂，电量与燃料不另记副本。
use mw_machine::{Dropped, Factory};
use mw_world::{BlockId, BlockPos, ChunkPos, World, WorldEvent, AIR};
use std::collections::BTreeMap;

/// 世界事件交给工厂。读档首次见到的终端先恢复，再按顺序执行同批的真实编辑。
/// 区块卸载不会拆机，反复进出视野也不会重复分配机器或电池编号。
pub fn apply(factory: &mut Factory, world: &World, events: &[WorldEvent]) -> Vec<Dropped> {
    let mut loaded = BTreeMap::<ChunkPos, BTreeMap<BlockPos, BlockId>>::new();
    for event in events {
        if let WorldEvent::ChunkLoaded(c) = event {
            loaded.entry(*c).or_default();
        }
    }
    if loaded.is_empty() {
        return factory.on_events(world, events);
    }
    // world 已是批末状态。首条编辑的 old 才是装载时的方块，包含同批就被拆掉的机器。
    for event in events {
        if let WorldEvent::BlockChanged { pos, old, .. } = *event {
            if let Some(before) = loaded.get_mut(&pos.chunk()) {
                before.entry(pos).or_insert(old);
            }
        }
    }
    let mut all = Vec::with_capacity(events.len());
    for event in events {
        all.push(*event);
        if let WorldEvent::ChunkLoaded(c) = *event {
            if let Some(before) = loaded.remove(&c) {
                present_in(factory, world, c, before, &mut all);
            }
        }
    }
    factory.on_events(world, &all)
}

fn present_in(
    f: &Factory,
    world: &World,
    c: ChunkPos,
    mut before: BTreeMap<BlockPos, BlockId>,
    out: &mut Vec<WorldEvent>,
) {
    let terminal = |id| f.machines.is_machine(id) || f.power.is_terminal(id);
    if let Some(chunk) = world.chunk(c) {
        if chunk.palette().iter().any(|&b| terminal(b)) {
            let origin = c.origin();
            for (p, id) in chunk.iter().filter(|&(_, b)| terminal(b)) {
                let pos = origin.offset([p.x.into(), p.y.into(), p.z.into()]);
                before.entry(pos).or_insert(id);
            }
        }
    }
    // 保持原先的 x、y、z 登记顺序，不能让调色板或遍历顺序改变同优先级分电。
    for (pos, new) in before {
        if terminal(new)
            && f.machines.machine_at(pos).is_none()
            && f.power.source_at(pos).is_none()
            && f.power.store_at(pos).is_none()
        {
            out.push(WorldEvent::BlockChanged { pos, old: AIR, new });
        }
    }
}

/// 给指定位置的发电机投入物品，返回实际接受的件数。
pub fn insert_fuel(f: &mut Factory, pos: BlockPos, id: u32, n: u32) -> u32 {
    f.power.insert_fuel(f.plant.grid_mut(), pos, id, n)
}
