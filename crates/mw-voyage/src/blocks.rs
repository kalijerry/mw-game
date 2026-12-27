//! 远行的方块、物品和配方登记。

use crate::capsule::{
    BEACON, CONSOLE, CONSOLE_DEEP, CONSOLE_NEAR, CONSOLE_REEF, HULL, NOSE, PAD, TANK,
};
use crate::structures::{CARGO_CONSOLE, DRILL, MAST, POD, RAIL, STRUT};
use mw_items::{Catalog, DataError};
use mw_world::{BlockDef, BlockId, Registry, TextureLayout, UNBREAKABLE};

/// 登记远行方块，排在调用方已登记的全部方块之后。
pub fn register_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let blocks = [PAD, CONSOLE, TANK, HULL, NOSE, BEACON];
    let freight = [DRILL, MAST, STRUT, CARGO_CONSOLE, RAIL, POD];
    blocks
        .into_iter()
        .chain(freight)
        .chain([CONSOLE_NEAR, CONSOLE_DEEP, CONSOLE_REEF])
        .chain(crate::outpost::blocks())
        .map(|name| {
            let textures = slots.solid(name, TextureLayout::Cube)?.textures;
            let mut def = BlockDef::solid(name, textures[0]);
            def.textures = textures;
            def.usable = [BEACON, CARGO_CONSOLE, crate::outpost::CONSOLE].contains(&name)
                || crate::capsule::Ship::of_console(name).is_some();
            def.break_ms = if name == BEACON { UNBREAKABLE } else { 1500 };
            if name == BEACON {
                (def.emission, def.emission_color) = (10, [126, 234, 240]);
            }
            reg.register(def)
        })
        .collect()
}

/// 追加远行物品和配方。用到工厂五档材料，须在工业分片物品之后调用。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    catalog.append(
        include_str!("../data/items.json"),
        include_str!("../data/recipes.json"),
    )
}
