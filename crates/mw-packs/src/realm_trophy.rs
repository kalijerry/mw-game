//! 六厅纪念台方块：可摆放、可挖回、可右键查看队伍解封记录的一格装饰台座。
//!
//! 物品已由 `world-gated-realm-later` 分片接入，这里只在全部旧方块之后追加同名方块，
//! 不挪动已有方块编号；不登记为机器，电缆和管道不会连上来。

use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 六座矿厅纪念台的方块全名与发光颜色（与各厅岩色一致）。
pub const REALM_TROPHIES: [(&str, [u8; 3]); 6] = [
    ("base:realm_trophy_1", [125, 220, 200]),
    ("base:realm_trophy_2", [255, 224, 138]),
    ("base:realm_trophy_3", [166, 140, 244]),
    ("base:realm_trophy_4", [236, 90, 104]),
    ("base:realm_trophy_5", [153, 181, 82]),
    ("base:realm_trophy_6", [130, 210, 212]),
];

/// 方块全名属于哪一厅纪念台（`1..=6`）。
pub fn hall_of_block(name: &str) -> Option<u8> {
    REALM_TROPHIES
        .iter()
        .position(|(block, _)| *block == name)
        .map(|i| i as u8 + 1)
}

/// 方块全名是否是六厅纪念台之一。
pub fn is_realm_trophy(name: &str) -> bool {
    hall_of_block(name).is_some()
}

/// 把六种纪念台幂等追加到方块表末尾，保留已有编号；返回新登记个数。
pub fn register_blocks(registry: &mut Registry) -> Result<usize, String> {
    let mut added = 0;
    for (name, color) in REALM_TROPHIES {
        if registry.lookup(name).is_some() {
            continue;
        }
        let mut def = registry
            .texture_slots()
            .solid(name, TextureLayout::Capped)?;
        def.opaque = false;
        def.solid = true;
        def.usable = true;
        def.emission = 4;
        def.emission_color = color;
        registry.register(def)?;
        added += 1;
    }
    Ok(added)
}
