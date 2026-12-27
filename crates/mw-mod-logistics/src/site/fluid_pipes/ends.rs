//! 储罐端点和当前接入的设备。

use super::*;
use mw_world::BlockAccess;

/// 普通接线和读档恢复共用同一份泵件设置。指定罐不存在时不改抽其他罐。
pub(super) fn open_end(
    factory: &Factory,
    tanks: &mut super::super::tanks::Tanks,
    world: &World,
    chain: &Chain,
    source: bool,
    parked: bool,
) -> Option<(End, Shared<Tank>)> {
    // 接管面上的泵件选罐：来源端选输出罐，接收端选输入罐。
    let (pos, cell) = if source {
        (chain.source, chain.cells[0])
    } else {
        (chain.target, *chain.cells.last().expect("非空流体管"))
    };
    let outlet = tanks.outlet(pos, cell);
    if let Some(id) = factory.machines.machine_at(pos) {
        let tank = factory.machine_tank(id, source, usize::from(outlet.unwrap_or(1) - 1))?;
        return Some((End::Machine(id, outlet), tank));
    }
    if outlet.is_some_and(|number| number != 1) {
        return None;
    }
    let tank = if parked && world.block(pos).is_none() {
        tanks.all().get(&pos)?.clone()
    } else {
        tanks.tank_at(world, pos)?
    };
    let identity = Arc::as_ptr(&tank) as *const () as usize;
    Some((End::Tank(pos, identity), tank))
}

/// 原端点的运行对象是否仍存在且身份未变。
pub(super) fn end_alive(
    factory: &Factory,
    tanks: &super::super::tanks::Tanks,
    end: End,
    pos: BlockPos,
) -> bool {
    match end {
        End::Machine(id, _) => factory.machines.machine_at(pos) == Some(id),
        End::Tank(p, id) => {
            p == pos
                && tanks
                    .all()
                    .get(&p)
                    .is_some_and(|t| Arc::as_ptr(t) as *const () as usize == id)
        }
    }
}

pub(super) fn link_for(run: &Run, tanks: &super::super::tanks::Tanks) -> FluidLink {
    let metal = |t: u8| Material {
        class: Class::Metal,
        tier: u32::from(t),
    };
    let segs: Vec<FluidSegment> = run
        .chain
        .tiers
        .iter()
        .map(|&t| {
            TierRules
                .fluid_segment(metal(t), Size::Standard)
                .unwrap_or(FluidSegment::tier(0))
        })
        .collect();
    let mut line = FluidLine::new(segs);
    let chain = &run.chain;
    if matches!(run.ends.0, End::Machine(_, Some(_))) {
        line.require_receiver_space();
    }
    line.bind_ports(
        tanks.ports.connect(chain.source, chain.cells[0]),
        tanks
            .ports
            .connect(chain.target, *chain.cells.last().expect("非空流体管")),
    );
    line.rating = run
        .chain
        .tiers
        .iter()
        .map(|&t| TierRules.heat_rating(metal(t)))
        .min()
        .unwrap_or(line.rating);
    FluidLink {
        line,
        src: run.tanks.0.clone(),
        dst: run.tanks.1.clone(),
    }
}
