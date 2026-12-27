//! 井口液：抽油机按不同增产办法从原油田取液，再进三相分离。
//!
//! 流体名决定办法，办法要的气、水和砂由配方在设备里扣，这里只管田给多少。

use crate::Wells;
use mw_fluidfield::reservoir::{lift_percent, recovery_percent, Method, Reservoir};
use mw_fluidfield::{gathering, Field};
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
    /// `pos` 这台设备取 `fluid` 时的产量百分数和所用办法；直接抽田里的流体没有办法。
    /// `None` 表示和这块田对不上或出不了液。井口液要先在原位打完井。
    pub(crate) fn percent_for(
        &self,
        pos: BlockPos,
        field: &Field,
        fluid: FluidId,
    ) -> Option<(u32, Option<Method>)> {
        let name = self.names.get(&fluid)?;
        if *name == field.fluid {
            return Some((100, None));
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
        let base = lift_percent(&res, current, method, self.lifted_cycles(pos, method));
        let water = method == Method::Water;
        let spot = (pos.x, pos.z);
        let percent = match self.free {
            true => base,
            false => gathering::percent(base, spot, water, &self.layout()),
        };
        (percent > 0).then_some((percent, Some(method)))
    }

    /// `pos` 这口井用 `method` 已经采过的周期数。
    pub fn lifted_cycles(&self, pos: BlockPos, method: Method) -> u32 {
        let slot = slot_of(method);
        slot.and_then(|i| Some(self.ages.get(&pos)?[i]))
            .unwrap_or(0)
    }

    /// 新开了一个周期：记下井龄，并按田上的井数扣掉密井损失。
    pub(crate) fn note_lift(&mut self, pos: BlockPos, field: &Field, method: Method, out: u32) {
        if method == Method::Water {
            self.watering.insert(pos);
        } else {
            self.watering.remove(&pos);
        }
        if let Some(i) = slot_of(method) {
            let age = &mut self.ages.entry(pos).or_default()[i];
            *age = age.saturating_add(1);
        }
        let res = Reservoir::of(field);
        let wells = self
            .bores
            .iter()
            .filter(|(p, &metres)| {
                metres >= res.depth && self.field_at(**p).is_some_and(|f| f.id == field.id)
            })
            .count();
        self.ledger
            .squander(field, out, recovery_percent(wells as u32));
    }
}

/// 只有注水和压裂随井龄变化。
fn slot_of(method: Method) -> Option<usize> {
    match method {
        Method::Water => Some(0),
        Method::Fracture => Some(1),
        Method::Natural | Method::GasLift => None,
    }
}
