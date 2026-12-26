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
        light: Some((8, [0xff, 0x9a, 0x4a])),
    },
    UtilitySpec {
        name: SMOKER,
        layout: TextureLayout::Faced,
        opaque: true,
        break_ms: 2_000,
        light: Some((8, [0xff, 0x9a, 0x4a])),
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
