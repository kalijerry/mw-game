//! 造船用的钢板：铁、钢两种料，铆接、焊接两种接法。
//!
//! 轴向状态族：顺着点击的面接出去的方向就是条带方向。装到载具上以后怎么受力见 `mw-fleet`。

use mw_world::{BlockId, HarvestReq, Registry, StateKind, ToolKind};

use crate::construction::solid;

/// 登记四种钢板，返回各族第一个编号。
pub(crate) fn register(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let names = [
        "base:iron_hull_riveted",
        "base:iron_hull_welded",
        "base:steel_hull_riveted",
        "base:steel_hull_welded",
    ];
    let mut firsts = Vec::with_capacity(names.len());
    for name in names {
        let mut def = solid(reg, name, None)?;
        def.break_ms = 2500;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        firsts.push(reg.register_stateful(def, StateKind::Axis)?);
    }
    Ok(firsts)
}
