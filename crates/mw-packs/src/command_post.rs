//! 指挥台与工程仓的内容声明：方块与放置物品，随方块状态包装配。用法见 `mw-command`、`mw-crew`。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 指挥台（右键使用）与工程仓（箱子）两个方块。已有同名方块时跳过。
pub fn register_block(registry: &mut Registry) -> Result<(), String> {
    for name in [mw_command::POST_BLOCK, mw_crew::DEPOT_BLOCK] {
        if registry.lookup(name).is_some() {
            continue;
        }
        let mut def = registry
            .texture_slots()
            .solid(name, TextureLayout::Capped)?;
        def.usable = true;
        registry.register(def)?;
    }
    Ok(())
}

/// 两个方块的放置物品与暂定配方（待平衡）。指挥台另可用面板厂的液晶显示屏做，省掉电路板和玻璃。
pub fn append_item(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [{"key": "command_post", "name": "指挥台", "category": "device",
        "max_stack": 16, "color": 3170224},
        {"key": "work_depot", "name": "工程仓", "category": "device",
        "max_stack": 16, "color": 13934646}]}"#;
    let recipes = r#"{"recipes": [{"id": "command_post", "station": "workbench",
        "shape": ["GGG", "PCP", "P P"], "key": {"P": "iron_plate", "G": "glass", "C": "circuit"},
        "output": {"item": "command_post", "count": 1}},
        {"id": "work_depot", "station": "workbench",
        "shape": ["PCP", "PBP", "PPP"], "key": {"P": "iron_plate", "C": "circuit", "B": "chest"},
        "output": {"item": "work_depot", "count": 1}}]}"#;
    catalog.append(items, recipes)?;
    // 只装部分内容时没有面板厂的屏幕，这条就不加。
    if !catalog.has_item("display_panel") {
        return Ok(());
    }
    let panel = r#"{"recipes": [{"id": "command_post_panel", "station": "assembler", "time_ms": 4000, "energy": 80,
        "inputs": [{"item": "display_panel", "count": 2}, {"item": "plate_aluminum", "count": 2}],
        "output": {"item": "command_post", "count": 1}}]}"#;
    catalog.append(r#"{"items": []}"#, panel)
}
