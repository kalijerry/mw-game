//! 权威端掉落物流体查询：覆盖静水与流动水 `water_flow1..7`，复用 `mw_world::fluid` 计算流向与液面。

use super::super::block_table::BlockTable;
use mw_coord::Coord;
use mw_world::{BlockAccess, BlockDef, BlockId, BlockPos, BlockRegistry, FluidInfo};

/// 将存档 [`BlockTable`] 适配为只读流体查询所需的最小 [`BlockRegistry`]。
struct TableFluidRegistry<'a>(&'a BlockTable);

impl BlockRegistry for TableFluidRegistry<'_> {
    fn def(&self, _id: BlockId) -> Option<&BlockDef> {
        None
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.0.id(name)
    }

    fn len(&self) -> usize {
        self.0.len()
    }

    fn is_solid(&self, id: BlockId) -> bool {
        self.0.is_solid(id)
    }

    fn is_liquid(&self, id: BlockId) -> bool {
        self.0.is_liquid(id)
    }

    fn fluid(&self, id: BlockId) -> Option<FluidInfo> {
        self.0.fluid(id)
    }
}

/// 规则表未就绪前的名称兜底：完整识别 `water` 与 `water_flow1..7`。
pub(super) fn is_water_name(name: &str) -> bool {
    let body = name.split_once(':').map_or(name, |(_, rest)| rest);
    body == "water"
        || body
            .strip_prefix("water_flow")
            .is_some_and(|lvl| matches!(lvl, "1" | "2" | "3" | "4" | "5" | "6" | "7"))
}

/// 判断规则表下的方块是否属于液体（覆盖静水、流动水、熔岩及含水伴生方块）。
pub(in crate::authority) fn is_wet(table: &BlockTable, id: BlockId) -> bool {
    table.fluid(id).is_some()
        || table.is_liquid(id)
        || table.submerged_in(id).is_some()
        || table.name(id).is_some_and(is_water_name)
}

/// 查询某格的水平水流漂移速度（格/秒）；非流体或静水返回 `[0.0; 2]`。
pub(in crate::authority) fn cell_flow(
    view: &dyn BlockAccess,
    table: &BlockTable,
    cell: [Coord; 3],
) -> [f32; 2] {
    mw_world::fluid::drift(
        view,
        &TableFluidRegistry(table),
        BlockPos::new(cell[0], cell[1], cell[2]),
    )
}

/// 查询某格的顶层液面世界 `y` 高度（格）；非流体返回 `None`。
pub(in crate::authority) fn cell_surface_y(
    view: &dyn BlockAccess,
    table: &BlockTable,
    cell: [Coord; 3],
) -> Option<f64> {
    mw_world::fluid::surface_y(
        view,
        &TableFluidRegistry(table),
        BlockPos::new(cell[0], cell[1], cell[2]),
    )
    .map(f64::from)
}
