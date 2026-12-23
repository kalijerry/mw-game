//! 库网提供的稀有矿种与生成规格。

use mw_world::BlockRegistry;
use mw_worldgen::rare_ore::RareOre;

/// 两种稀有矿的方块名，生成器接线要先把它们登记进自己的编号表。
pub const ORE_BLOCKS: [&str; 2] = ["base:vault_ore_resonite", "base:vault_ore_resonite_charged"];

/// 晶体网络的两种矿：共振晶矿在中深层，充能共振晶矿更深更稀有。
/// 调用 [`crate::register_vault_blocks`] 后按名称查编号，任一矿种缺失即报错。
/// 矿种顺序参与种子选址，必须与原有存档一致。
pub fn vault_ores(registry: &dyn BlockRegistry) -> Result<Vec<RareOre>, String> {
    let find = |name: &str| {
        registry
            .lookup(name)
            .ok_or_else(|| format!("方块表里没有 {name}"))
    };
    Ok(vec![
        RareOre {
            block: find(ORE_BLOCKS[0])?,
            y_min: 8,
            y_max: 44,
            permille: 90,
            radius: 2,
        },
        RareOre {
            block: find(ORE_BLOCKS[1])?,
            y_min: 4,
            y_max: 22,
            permille: 25,
            radius: 2,
        },
    ])
}
