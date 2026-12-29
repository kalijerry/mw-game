//! 造船用的钢板：铁、钢两种料，铆接、焊接两种接法。
//!
//! 轴向状态族：顺着点击的面接出去的方向就是条带方向。装到载具上以后怎么受力见 `mw-fleet`。

use mw_world::{BlockDef, BlockId, HarvestReq, Registry, StateKind, TextureLayout, ToolKind};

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
        // 三个走向各占自己的槽，材质包才能按走向给每一面画接缝。
        let mut slots = reg.texture_slots();
        let up = slots.solid(name, TextureLayout::Capped)?.textures;
        let east_west = slots.solid(name, TextureLayout::Capped)?.textures;
        let north_south = slots.solid(name, TextureLayout::Faced)?.textures;
        let mut def = BlockDef::solid(name, up[0]);
        def.textures = up;
        def.break_ms = 2500;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        // 六面顺序：东、西、上、下、南、北。端面落在走向的那根轴上。
        let [run, end] = [east_west[0], east_west[2]];
        let [side, top, cap] = [north_south[0], north_south[4], north_south[2]];
        firsts.push(
            reg.register_stateful_textured(def, StateKind::Axis, |i| match i {
                1 => [end, end, run, run, run, run],
                2 => [side, side, top, top, cap, cap],
                _ => up,
            })?,
        );
    }
    Ok(firsts)
}
