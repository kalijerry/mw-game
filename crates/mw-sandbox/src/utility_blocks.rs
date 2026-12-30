//! 纯底座实用方块（炼矿炉、烤食炉、锻砧）登记。
//!
//! 追加在全部已有方块之后，不扰动既有方块编号；若工厂等可选包已提前登记同名方块（如 `base:anvil`），
//! 则自动跳过以避免重复键冲突。

use mw_world::{BlockId, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind};

/// 高速炼矿炉：只接受矿石、粗矿与金属废料，2× 速度烧炼。
pub const BLAST_FURNACE: &str = "base:blast_furnace";
/// 高速烤食炉：只接受生食，2× 速度烤制。
pub const SMOKER: &str = "base:smoker";
/// 锻砧：纯底座与工厂共用方块名；工厂启用时由其先行登记，纯底座时在末尾补齐。
pub const ANVIL: &str = "base:anvil";

/// 实用方块按固定末尾追加顺序排列。
pub const UTILITY_BLOCKS: [&str; 3] = [BLAST_FURNACE, SMOKER, ANVIL];

/// 燃烧态通用熔炉（发光，拆毁仍掉落 `furnace`）。
pub const FURNACE_LIT: &str = "base:furnace_lit";
/// 燃烧态高速炼矿炉（发光，拆毁仍掉落 `blast_furnace`）。
pub const BLAST_FURNACE_LIT: &str = "base:blast_furnace_lit";
/// 燃烧态高速烤食炉（发光，拆毁仍掉落 `smoker`）。
pub const SMOKER_LIT: &str = "base:smoker_lit";
/// 三类炉具燃烧态方块名。
pub const FURNACE_LIT_BLOCKS: [&str; 3] = [FURNACE_LIT, BLAST_FURNACE_LIT, SMOKER_LIT];

/// 炉具燃烧态的统一亮度。
pub const FURNACE_LIT_EMISSION: u8 = 13;
const FURNACE_LIT_COLOR: [u8; 3] = [0xff, 0x9a, 0x4a];

struct UtilitySpec {
    name: &'static str,
    layout: TextureLayout,
    opaque: bool,
    break_ms: u32,
    light: Option<(u8, [u8; 3])>,
}

const SPECS: [UtilitySpec; 3] = [
    UtilitySpec {
        name: BLAST_FURNACE,
        layout: TextureLayout::Faced,
        opaque: true,
        break_ms: 2_000,
        light: None,
    },
    UtilitySpec {
        name: SMOKER,
        layout: TextureLayout::Faced,
        opaque: true,
        break_ms: 2_000,
        light: None,
    },
    UtilitySpec {
        name: ANVIL,
        layout: TextureLayout::Cube,
        opaque: false,
        break_ms: 3_000,
        light: None,
    },
];

/// 在已有方块之后按需登记缺失的实用方块，返回本次新增的编号。
pub fn register_utility_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    for spec in SPECS {
        if reg.lookup(spec.name).is_some() {
            continue;
        }
        let mut def = slots.solid(spec.name, spec.layout)?;
        def.opaque = spec.opaque;
        def.usable = true;
        def.break_ms = spec.break_ms;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        if let Some((level, color)) = spec.light {
            (def.emission, def.emission_color) = (level, color);
        }
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}

/// 在已有方块之后登记三类炉具的燃烧态发光变体（`*_lit`），复用熄灭态纹理与形状。
pub fn register_furnace_lit_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let pairs = [
        ("base:furnace", FURNACE_LIT),
        (BLAST_FURNACE, BLAST_FURNACE_LIT),
        (SMOKER, SMOKER_LIT),
    ];
    let mut ids = Vec::new();
    for (base, lit) in pairs {
        if reg.lookup(lit).is_some() {
            continue;
        }
        let mut def = if let Some(src) = reg.lookup(base).and_then(|id| reg.def(id)) {
            src.clone()
        } else {
            let mut slots = reg.texture_slots();
            slots.solid(lit, TextureLayout::Faced)?
        };
        def.name = lit.to_owned();
        def.usable = true;
        def.emission = FURNACE_LIT_EMISSION;
        def.emission_color = FURNACE_LIT_COLOR;
        if def.harvest.is_none() {
            def.harvest = Some(HarvestReq {
                kind: ToolKind::Pickaxe,
                min_tier: 1,
            });
        }
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
