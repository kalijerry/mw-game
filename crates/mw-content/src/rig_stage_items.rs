//! 大机器拆出来的工序段：方块、物品和配方（数量全部暂定）。哪台机器要哪几段在工厂宿主里定。

use crate::whole_machine_items::{append, parts, register, Entry};
use mw_items::{Catalog, DataError};
use mw_world::{BlockId, Registry};

/// 编号、名字和配料。
const STAGES: [Entry; 5] = [
    ("cast_moulder", "砂型造型机", &parts(12, 6, 1)),
    ("cast_cooler", "铸型冷却隧道", &parts(10, 4, 1)),
    ("cast_shaker", "落砂开箱机", &parts(12, 6, 1)),
    ("melt_teemer", "钢水浇注位", &parts(14, 6, 1)),
    ("vacuum_pumps", "真空泵组", &parts(8, 4, 1)),
];

/// 登记这些工序段的方块，已有的跳过，返回新编号（朝北的那个）。
pub fn register_rig_stage_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    register(reg, &STAGES)
}

/// 追加这些工序段的物品和装配配方；配料须已在表里。
pub fn append_rig_stages(catalog: &mut Catalog) -> Result<(), DataError> {
    append(catalog, &STAGES)
}
