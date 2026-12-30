//! 唱片机方块的定义与登记。播放、曲目编号与箱体联动规则在 `mw_mod_containers::jukebox`，这里只登记方块。
//!
//! 追加在全部已有方块之后，不扰动既有方块编号。

use mw_world::{BlockId, BlockRegistry, Registry, TextureLayout};

/// 唱片机方块名；与物品 `jukebox` 对应。
pub const JUKEBOX_BLOCK: &str = "base:jukebox";

/// 登记唱片机方块（已存在时直接复用其编号，保持幂等）。
pub fn register_jukebox_block(reg: &mut Registry) -> Result<BlockId, String> {
    if let Some(id) = reg.lookup(JUKEBOX_BLOCK) {
        return Ok(id);
    }
    let mut slots = reg.texture_slots();
    let mut def = slots.solid(JUKEBOX_BLOCK, TextureLayout::Capped)?;
    def.break_ms = 900;
    def.usable = true;
    reg.register(def).map_err(|e| e.to_string())
}
