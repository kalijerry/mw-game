//! 重力方块遇水转化时，检查六个相接面是否通到水。

use crate::cells::Cells;
use mw_world::fluid_def::FluidClass;
use mw_world::{BlockId, BlockPos, Face};

pub(crate) fn product(cells: &Cells, pos: BlockPos, target: Option<BlockId>) -> Option<BlockId> {
    target.filter(|_| {
        let reg = cells.reg();
        Face::ALL.into_iter().any(|face| {
            let neighbor = pos.neighbor(face);
            let Some(fluid) = cells.fluid_at(neighbor) else {
                return false;
            };
            reg.fluid_kind(fluid.kind)
                .is_some_and(|kind| kind.class == FluidClass::Water)
                && cells.fluid_passes(neighbor, face.opposite().normal())
        })
    })
}
