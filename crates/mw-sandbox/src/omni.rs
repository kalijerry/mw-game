//! 放下的万象仪：一个可右键的方块。供电由电力分片按方块名登记，规则在 `mw_omni`。

use mw_world::{BlockDef, BlockId, BlockRegistry, Registry, TextureLayout};

/// 万象仪方块名，和同名物品对应。
pub const OMNI_BLOCK: &str = "base:omni_instrument";

/// 登记万象仪方块；排在其他方块之后，以免改动既有编号。
pub fn register_omni_block(reg: &mut Registry) -> Result<BlockId, String> {
    let textures = match reg.lookup("base:iron_block").and_then(|id| reg.def(id)) {
        Some(def) => def.textures,
        None => {
            let mut slots = reg.texture_slots();
            slots.solid(OMNI_BLOCK, TextureLayout::Cube)?.textures
        }
    };
    let mut def = BlockDef::solid(OMNI_BLOCK, textures[0]);
    def.textures = textures;
    def.break_ms = 900;
    def.usable = true;
    reg.register(def).map_err(|e| e.to_string())
}
