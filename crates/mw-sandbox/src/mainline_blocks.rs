//! 底座四幕主线方块登记。追加在全部已有方块之后，不扰动既有方块编号。

use mw_world::{BlockId, HarvestReq, Registry, TextureLayout, ToolKind, UNBREAKABLE};

/// 深晶矿（主世界深层，需 3 级及以上镐开采，掉落 `deep_crystal`）。
pub const ORE_DEEP_CRYSTAL: &str = "base:ore_deep_crystal";
/// 裂隙石（需 4 级镐开采，用于构筑 4×5 裂隙门框）。
pub const RIFT_STONE: &str = "base:rift_stone";
/// 炽裂隙传送门膜面（非阻挡、半透明、发光、不可破坏）。
pub const CINDER_PORTAL: &str = "base:cinder_portal";
/// 终境圣所砖（不可破坏实心砖）。
pub const SANCTUM_BRICK: &str = "base:sanctum_brick";
/// 圣所门座（未点亮，可右键激活，不可破坏）。
pub const SANCTUM_PEDESTAL: &str = "base:sanctum_pedestal";
/// 圣所门座（已点亮，发光，不可破坏，无掉落）。
pub const SANCTUM_PEDESTAL_LIT: &str = "base:sanctum_pedestal_lit";
/// 终境圣所传送门膜面（非阻挡、半透明、发光、不可破坏）。
pub const SANCTUM_PORTAL: &str = "base:sanctum_portal";
/// 圣所晶柱（发光、可破坏、无掉落）。
pub const SANCTUM_CRYSTAL: &str = "base:sanctum_crystal";
/// 归途星门膜面（非阻挡、半透明、发光、不可破坏）。
pub const RETURN_PORTAL: &str = "base:return_portal";

/// 底座四幕主线的 9 个方块名称，按固定登记顺序排列。
pub const MAINLINE_BLOCKS: [&str; 9] = [
    ORE_DEEP_CRYSTAL,
    RIFT_STONE,
    CINDER_PORTAL,
    SANCTUM_BRICK,
    SANCTUM_PEDESTAL,
    SANCTUM_PEDESTAL_LIT,
    SANCTUM_PORTAL,
    SANCTUM_CRYSTAL,
    RETURN_PORTAL,
];

/// 在已有方块之后依次登记底座主线的 9 个方块，返回新增编号。
///
/// 传送门与已点亮门座均设为 [`UNBREAKABLE`]，保证权威物理判定为不可替换，
/// 同时避免 `_lit` 后缀映射带来意外回收。
pub fn register_mainline_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let specs: [(
        &str,
        TextureLayout,
        bool,
        bool,
        bool,
        u32,
        Option<u8>,
        Option<(u8, [u8; 3])>,
        bool,
    ); 9] = [
        (
            ORE_DEEP_CRYSTAL,
            TextureLayout::Cube,
            true,
            true,
            false,
            4_000,
            Some(3),
            None,
            false,
        ),
        (
            RIFT_STONE,
            TextureLayout::Cube,
            true,
            true,
            false,
            6_000,
            Some(4),
            None,
            false,
        ),
        (
            CINDER_PORTAL,
            TextureLayout::Cube,
            false,
            false,
            true,
            UNBREAKABLE,
            None,
            Some((12, [0xff, 0x6e, 0x2a])),
            false,
        ),
        (
            SANCTUM_BRICK,
            TextureLayout::Cube,
            true,
            true,
            false,
            UNBREAKABLE,
            None,
            None,
            false,
        ),
        (
            SANCTUM_PEDESTAL,
            TextureLayout::Capped,
            true,
            true,
            false,
            UNBREAKABLE,
            None,
            None,
            true,
        ),
        (
            SANCTUM_PEDESTAL_LIT,
            TextureLayout::Capped,
            true,
            true,
            false,
            UNBREAKABLE,
            None,
            Some((11, [0x66, 0xe0, 0xff])),
            false,
        ),
        (
            SANCTUM_PORTAL,
            TextureLayout::Cube,
            false,
            false,
            true,
            UNBREAKABLE,
            None,
            Some((13, [0x7b, 0x5c, 0xff])),
            false,
        ),
        (
            SANCTUM_CRYSTAL,
            TextureLayout::Cube,
            true,
            false,
            false,
            500,
            None,
            Some((15, [0xc0, 0x84, 0xfc])),
            false,
        ),
        (
            RETURN_PORTAL,
            TextureLayout::Cube,
            false,
            false,
            true,
            UNBREAKABLE,
            None,
            Some((14, [0xe8, 0xf4, 0xff])),
            false,
        ),
    ];
    let mut ids = Vec::with_capacity(specs.len());
    for (name, layout, solid, opaque, translucent, break_ms, pick_tier, light, usable) in specs {
        let mut def = slots.solid(name, layout)?;
        def.solid = solid;
        def.opaque = opaque;
        def.translucent = translucent;
        def.break_ms = break_ms;
        def.usable = usable;
        def.harvest = pick_tier.map(|min_tier| HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier,
        });
        if let Some((level, color)) = light {
            def.emission = level;
            def.emission_color = color;
        }
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
