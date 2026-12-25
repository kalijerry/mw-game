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

struct MainlineSpec {
    name: &'static str,
    layout: TextureLayout,
    solid: bool,
    opaque: bool,
    translucent: bool,
    break_ms: u32,
    pick_tier: Option<u8>,
    light: Option<(u8, [u8; 3])>,
    usable: bool,
}

/// 在已有方块之后依次登记底座主线的 9 个方块，返回新增编号。
///
/// 传送门与已点亮门座均设为 [`UNBREAKABLE`]，保证权威物理判定为不可替换，
/// 同时避免 `_lit` 后缀映射带来意外回收。
pub fn register_mainline_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    const SPECS: [MainlineSpec; 9] = [
        MainlineSpec {
            name: ORE_DEEP_CRYSTAL,
            layout: TextureLayout::Cube,
            solid: true,
            opaque: true,
            translucent: false,
            break_ms: 4_000,
            pick_tier: Some(3),
            light: None,
            usable: false,
        },
        MainlineSpec {
            name: RIFT_STONE,
            layout: TextureLayout::Cube,
            solid: true,
            opaque: true,
            translucent: false,
            break_ms: 6_000,
            pick_tier: Some(4),
            light: None,
            usable: false,
        },
        MainlineSpec {
            name: CINDER_PORTAL,
            layout: TextureLayout::Cube,
            solid: false,
            opaque: false,
            translucent: true,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: Some((12, [0xff, 0x6e, 0x2a])),
            usable: false,
        },
        MainlineSpec {
            name: SANCTUM_BRICK,
            layout: TextureLayout::Cube,
            solid: true,
            opaque: true,
            translucent: false,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: None,
            usable: false,
        },
        MainlineSpec {
            name: SANCTUM_PEDESTAL,
            layout: TextureLayout::Capped,
            solid: true,
            opaque: true,
            translucent: false,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: None,
            usable: true,
        },
        MainlineSpec {
            name: SANCTUM_PEDESTAL_LIT,
            layout: TextureLayout::Capped,
            solid: true,
            opaque: true,
            translucent: false,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: Some((11, [0x66, 0xe0, 0xff])),
            usable: false,
        },
        MainlineSpec {
            name: SANCTUM_PORTAL,
            layout: TextureLayout::Cube,
            solid: false,
            opaque: false,
            translucent: true,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: Some((13, [0x7b, 0x5c, 0xff])),
            usable: false,
        },
        MainlineSpec {
            name: SANCTUM_CRYSTAL,
            layout: TextureLayout::Cube,
            solid: true,
            opaque: false,
            translucent: false,
            break_ms: 500,
            pick_tier: None,
            light: Some((15, [0xc0, 0x84, 0xfc])),
            usable: false,
        },
        MainlineSpec {
            name: RETURN_PORTAL,
            layout: TextureLayout::Cube,
            solid: false,
            opaque: false,
            translucent: true,
            break_ms: UNBREAKABLE,
            pick_tier: None,
            light: Some((14, [0xe8, 0xf4, 0xff])),
            usable: false,
        },
    ];
    let mut ids = Vec::with_capacity(SPECS.len());
    for spec in SPECS {
        let mut def = slots.solid(spec.name, spec.layout)?;
        def.solid = spec.solid;
        def.opaque = spec.opaque;
        def.translucent = spec.translucent;
        def.break_ms = spec.break_ms;
        def.usable = spec.usable;
        def.harvest = spec.pick_tier.map(|min_tier| HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier,
        });
        if let Some((level, color)) = spec.light {
            def.emission = level;
            def.emission_color = color;
        }
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
