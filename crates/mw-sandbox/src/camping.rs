//! 露营与基础生存小物：干草捆、16 色羊毛半砖与无碰撞可坐坐垫、蛋糕（7 次进食 + 比较器 0–14）。
//!
//! 全部方块追加在现有方块表末尾，不扰动任何历史编号；已登记的同名方块自动跳过。

use mw_world::{Aabb, BlockDef, BlockId, BlockRegistry, Coord, Registry, TextureLayout};

/// 干草捆方块名（落点减免 80% 跌落伤；置于篝火下方使炊烟升高）。
pub const HAY_BALE: &str = "base:hay_bale";
/// 完整蛋糕方块名（放置后可分 7 次右键进食，支持比较器 0–14 读数）。
pub const CAKE: &str = "base:cake";
/// 蛋糕最大进食次数。
pub const CAKE_MAX_BITES: u8 = 7;
/// 每次吃蛋糕恢复的基础饱足点数。
pub const CAKE_BITE_SATIETY: u32 = 2;
/// 每次吃蛋糕恢复的饱和度（毫点）。
pub const CAKE_BITE_SATURATION_MILLI: u32 = 400;

/// 16 色标准染料后缀（与坐垫、羊毛半砖一一对应）。
pub const COLORS_16: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];

/// 全部 7 种蛋糕方块态（完整 + 吃掉 1..=6 口）。
pub const CAKE_BLOCKS: [&str; 7] = [
    CAKE,
    "base:cake_b1",
    "base:cake_b2",
    "base:cake_b3",
    "base:cake_b4",
    "base:cake_b5",
    "base:cake_b6",
];

/// 返回指定颜色的羊毛半砖方块名。
pub fn wool_slab_name(color: &str) -> String {
    format!("base:wool_slab_{color}")
}

/// 返回指定颜色的坐垫方块名。
pub fn cushion_name(color: &str) -> String {
    format!("base:cushion_{color}")
}

/// 判断方块名是否为 16 色坐垫之一。
pub fn is_cushion(name: &str) -> bool {
    name.strip_prefix("base:cushion_")
        .is_some_and(|c| COLORS_16.contains(&c))
}

/// 右键坐在坐垫上时玩家脚底的世界坐标。
pub fn cushion_seat_pos(pos: [Coord; 3]) -> [f64; 3] {
    [
        pos[0] as f64 + 0.5,
        pos[1] as f64 + 0.2,
        pos[2] as f64 + 0.5,
    ]
}

/// 计算落在干草捆上时的实际跌落伤害（减免 80%，保留 20% 整数下取整）。
pub const fn hay_bale_fall_damage(raw_damage: u32) -> u32 {
    raw_damage.saturating_mul(20) / 100
}

/// 判断方块名是否为蛋糕（完整或已吃部分）。
pub fn is_cake(name: &str) -> bool {
    CAKE_BLOCKS.contains(&name)
}

/// 返回蛋糕当前剩余可吃次数（`1..=7`）；不是蛋糕返回 `None`。
pub fn cake_bites_left(name: &str) -> Option<u8> {
    let idx = CAKE_BLOCKS.iter().position(|&b| b == name)?;
    Some(CAKE_MAX_BITES - idx as u8)
}

/// 返回吃掉一口蛋糕后应替换成的方块名；最后一口返回 `"base:air"`。
pub fn cake_next_block(name: &str) -> Option<&'static str> {
    let idx = CAKE_BLOCKS.iter().position(|&b| b == name)?;
    Some(CAKE_BLOCKS.get(idx + 1).copied().unwrap_or("base:air"))
}

/// 返回蛋糕对应的比较器信号读数（满 7 口为 14，每少一口减 2，空气或非蛋糕返回 0/`None`）。
pub fn cake_comparator_level(name: &str) -> Option<u8> {
    if name == "base:air" {
        return Some(0);
    }
    cake_bites_left(name).map(|left| left.saturating_mul(2))
}

/// 登记干草捆、16 色羊毛半砖、16 色无碰撞坐垫与 7 态蛋糕，返回新增方块编号。
pub fn register_camping_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut ids = Vec::new();
    let fallback_tex = fallback_textures(reg)?;
    if reg.lookup(HAY_BALE).is_none() {
        let mut def = BlockDef::solid(HAY_BALE, fallback_tex[0]);
        def.textures = fallback_tex;
        def.break_ms = 500;
        ids.push(reg.register(def)?);
    }
    let slab_shape = reg.intern_shape(vec![Aabb::new([0, 0, 0], [32, 16, 32])]);
    let cushion_shape = reg.intern_shape(vec![Aabb::new([2, 0, 2], [30, 4, 30])]);
    let wool_tex = reg
        .lookup("base:planks")
        .and_then(|id| reg.def(id))
        .map_or(fallback_tex, |d| d.textures);
    for color in COLORS_16 {
        let slab = wool_slab_name(color);
        if reg.lookup(&slab).is_none() {
            let mut def = BlockDef::solid(&slab, wool_tex[0]);
            def.textures = wool_tex;
            def.opaque = false;
            def.break_ms = 350;
            def.shape = slab_shape.clone();
            ids.push(reg.register(def)?);
        }
        let cushion = cushion_name(color);
        if reg.lookup(&cushion).is_none() {
            let mut def = BlockDef::solid(&cushion, wool_tex[0]);
            def.textures = wool_tex;
            def.solid = false;
            def.opaque = false;
            def.usable = true;
            def.needs_support = true;
            def.break_ms = 200;
            def.shape = cushion_shape.clone();
            ids.push(reg.register(def)?);
        }
    }
    for (idx, &cake) in CAKE_BLOCKS.iter().enumerate() {
        if reg.lookup(cake).is_some() {
            continue;
        }
        // 每吃一口沿 +x 侧缩进 4/32 格（7 态：2..30, 6..30, ..., 26..30）。
        let min_x = (2 + idx * 4).min(26) as u8;
        let shape = reg.intern_shape(vec![Aabb::new([min_x, 0, 2], [30, 16, 30])]);
        let mut def = BlockDef::solid(cake, wool_tex[0]);
        def.textures = wool_tex;
        def.opaque = false;
        def.usable = true;
        def.needs_support = true;
        def.break_ms = 400;
        def.shape = shape;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}

fn fallback_textures(reg: &mut Registry) -> Result<[u32; 6], String> {
    if let Some(def) = reg.lookup("base:planks").and_then(|id| reg.def(id)) {
        return Ok(def.textures);
    }
    let mut slots = reg.texture_slots();
    Ok(slots.solid(HAY_BALE, TextureLayout::Cube)?.textures)
}

/// 在注册表末尾统一补齐炉具燃烧态、熄灭篝火、草席床与露营方块，避免改动既有编号。
pub fn register_camping_tail(reg: &mut Registry) -> Result<(), String> {
    crate::utility_blocks::register_furnace_lit_blocks(reg)?;
    crate::campfire::register_campfire_unlit_block(reg)?;
    crate::bed::register_straw_bed_block(reg)?;
    register_camping_blocks(reg)?;
    Ok(())
}
