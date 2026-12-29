//! 六向发射器与投掷器方块的登记。容器存取与动作规则在 `mw_mod_containers::dispenser` 和宿主。
//!
//! 独立追加在已有方块表末尾登记，避免扰动既有方块编号。

use mw_world::{BlockDef, BlockId, Registry, StateKind, TextureLayout};

/// 发射器基准方块名（朝北），其余朝向由 [`StateKind::Facing6`] 派生。
pub const DISPENSER_BLOCK: &str = "base:dispenser";

/// 投掷器基准方块名（朝北），其余朝向由 [`StateKind::Facing6`] 派生。
pub const DROPPER_BLOCK: &str = "base:dropper";

/// 登记六向发射器与六向投掷器（各 6 个朝向变体），返回全部新增方块编号。
pub fn register_emitter_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut ids = Vec::with_capacity(usize::from(StateKind::Facing6.variants()) * 2);
    for name in [DISPENSER_BLOCK, DROPPER_BLOCK] {
        let mut slots = reg.texture_slots();
        let textures = slots.solid(name, TextureLayout::Faced)?.textures;
        let mut def = BlockDef::solid(name, textures[0]);
        def.textures = textures;
        def.break_ms = 900;
        def.usable = true;
        let first = reg.register_stateful(def, StateKind::Facing6)?;
        let count = u32::from(StateKind::Facing6.variants());
        ids.extend((0..count).map(|i| BlockId(first.0 + i)));
    }
    Ok(ids)
}
