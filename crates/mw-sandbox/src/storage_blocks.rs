//! 便携折叠储物箱（默认 + 16 色）与跨维个人绑定储物箱方块登记。
//!
//! 全部追加在既有方块末尾且跳过已登记名称，避免扰动历史方块编号。

use mw_items::STORAGE_COLORS;
use mw_world::{BlockId, BlockRegistry, HarvestReq, Registry, TextureLayout, ToolKind};

/// 默认无色便携折叠储物箱方块名。
pub const PORTABLE_BOX: &str = "base:portable_box";
/// 跨维个人绑定储物箱方块名。
pub const BOUND_CHEST: &str = "base:bound_chest";

/// 判断方块稳定名是否为便携折叠储物箱（含无色与 16 色）。
pub fn is_portable_box_block(name: &str) -> bool {
    name.starts_with("base:") && mw_items::storage::is_portable_box_key(name)
}

/// 判断方块稳定名是否为跨维个人绑定储物箱。
pub fn is_bound_chest_block(name: &str) -> bool {
    name == BOUND_CHEST
}

/// 列出全部便携折叠储物箱方块名（无色款在前，16 色按标准顺序在后）。
pub fn portable_box_blocks() -> Vec<String> {
    let mut names = Vec::with_capacity(1 + STORAGE_COLORS.len());
    names.push(PORTABLE_BOX.to_owned());
    for color in STORAGE_COLORS {
        names.push(format!("base:portable_box_{color}"));
    }
    names
}

/// 幂等登记全部便携折叠储物箱与跨维个人绑定储物箱方块，返回本次新增的编号。
pub fn register_storage_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut added = Vec::new();
    for name in portable_box_blocks() {
        if reg.lookup(&name).is_some() {
            continue;
        }
        let mut def = slots.solid(&name, TextureLayout::Faced)?;
        def.solid = true;
        def.opaque = true;
        def.usable = true;
        def.break_ms = 1_200;
        def.harvest = None;
        added.push(reg.register(def)?);
    }
    if reg.lookup(BOUND_CHEST).is_none() {
        let mut def = slots.solid(BOUND_CHEST, TextureLayout::Faced)?;
        def.solid = true;
        def.opaque = true;
        def.usable = true;
        def.break_ms = 5_000;
        def.emission = 7;
        def.emission_color = [0x6e, 0x4a, 0xc8];
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        added.push(reg.register(def)?);
    }
    Ok(added)
}
