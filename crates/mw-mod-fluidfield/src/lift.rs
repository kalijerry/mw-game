//! 井口液：抽油机按不同增产办法从原油田取液，再进三相分离。
//!
//! 流体名决定办法，办法要的气、水和砂由配方在设备里扣，这里只管田给多少。

use crate::Wells;
use mw_fluidfield::reservoir::{lift_percent, Method, Reservoir};
use mw_fluidfield::Field;
use mw_machine::FluidId;
use mw_world::BlockPos;

/// 井口液的流体名与开采办法。
const LIFTS: [(&str, Method); 4] = [
    ("well_fluid", Method::Natural),
    ("lifted_fluid", Method::GasLift),
    ("flooded_fluid", Method::Water),
    ("fractured_fluid", Method::Fracture),
];

pub(crate) fn names() -> impl Iterator<Item = &'static str> {
    LIFTS.iter().map(|&(name, _)| name)
}

impl Wells {
    /// `pos` 这台设备取 `fluid` 时的产量百分数；`None` 表示和这块田对不上或出不了液。
    /// 井口液要先在原位打完井。
    pub(crate) fn percent_for(&self, pos: BlockPos, field: &Field, fluid: FluidId) -> Option<u32> {
        let name = self.names.get(&fluid)?;
        if *name == field.fluid {
            return Some(100);
        }
        if field.fluid != "crude_oil" {
            return None;
        }
        let &(_, method) = LIFTS.iter().find(|(lift, _)| lift == name)?;
        let res = Reservoir::of(field);
        if self.drilled(pos) < res.depth {
            return None;
        }
        let current = res.pressure_at(self.ledger.reserve(field), field.reserve);
        Some(lift_percent(&res, current, method)).filter(|&p| p > 0)
    }
}
