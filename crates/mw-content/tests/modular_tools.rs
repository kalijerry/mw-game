//! 鹤嘴锄与重劈刀从工作台到能用：胚和刃部做得出、不和别的配方撞，点上刃部后能挖能砍。

use mw_items::{
    transfer::click_left, Cursor, Grid, ItemRegistry, ItemStack, RecipeRegistry, ToolKind,
};

fn book() -> (ItemRegistry, RecipeRegistry) {
    mw_content::default_items().unwrap()
}

fn stack(reg: &ItemRegistry, key: &str) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap_or_else(|| panic!("缺少 {key}")), 1)
}

/// 拿一件部件点背包里的工具，返回工具和手上剩下的东西。
fn click(reg: &ItemRegistry, tool: ItemStack, part: &str) -> (ItemStack, Option<ItemStack>) {
    let mut slot = Some(tool);
    let mut cursor = Cursor(Some(stack(reg, part)));
    click_left(reg, &mut slot, &mut cursor);
    (slot.expect("格子里应有东西"), cursor.0)
}

#[test]
fn every_tool_recipe_is_the_one_its_layout_makes() {
    let (_, recipes) = book();
    let mine: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| r.id.starts_with("shardm_modtool_"))
        .collect();
    // 2 个工具胚、2 种形状各 9 种刃部。
    assert_eq!(mine.len(), 20);
    for r in mine {
        let mut grid = Grid::new(3, 3);
        let mw_items::recipe::Kind::Shaped { w, cells, .. } = &r.kind else {
            panic!("{} 应是有序配方", r.id);
        };
        for (i, cell) in cells.iter().enumerate() {
            if let Some(item) = cell {
                grid.cells
                    .set(i / w * 3 + i % w, Some(ItemStack::new(*item, 1)));
            }
        }
        assert_eq!(grid.find(&recipes).map(|f| &f.id), Some(&r.id));
    }
}

#[test]
fn a_mattock_digs_once_a_blade_is_fitted() {
    let (reg, _) = book();
    let bare = stack(&reg, "tool_mattock");
    assert_eq!(reg.tool_spec(bare), None);

    // 形状不对的刃部装不上，点一下只是交换。
    let (slot, cursor) = click(&reg, bare, "blade_cleaver_iron");
    assert_eq!(slot, stack(&reg, "blade_cleaver_iron"));
    assert_eq!(cursor, Some(bare));

    let (tool, left) = click(&reg, bare, "blade_mattock_iron");
    assert_eq!(left, None);
    let spec = reg.tool_spec(tool).unwrap();
    assert_eq!((spec.kind, spec.tier), (ToolKind::Mattock, 3));
    assert_eq!(reg.tool_durability(tool), Some((350, 350)));

    let (bound, left) = click(&reg, tool, "fastener_steel");
    assert_eq!(left, None);
    assert_eq!(reg.tool_durability(bound), Some((500, 500)));
    let used = reg.damage_tool(bound, 1).unwrap();
    assert_eq!(reg.tool_durability(used), Some((499, 500)));
}

#[test]
fn a_cleaver_hits_by_its_blade() {
    let (reg, _) = book();
    let bare = stack(&reg, "tool_cleaver");
    assert_eq!(reg.weapon_key(bare), "tool_cleaver");
    let (tool, _) = click(&reg, bare, "blade_cleaver_titanium");
    assert_eq!(reg.weapon_key(tool), "blade_cleaver_titanium");
    assert_eq!(reg.tool_spec(tool), None);
    assert_eq!(reg.tool_durability(tool), Some((1000, 1000)));
}

#[test]
fn retired_tooling_items_are_gone() {
    let (reg, _) = book();
    for key in ["pattern_mattock", "mold_cleaver", "tool_shard"] {
        assert_eq!(reg.id(key), None, "{key} 还在");
    }
}
