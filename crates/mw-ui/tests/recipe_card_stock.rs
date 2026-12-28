//! 配方卡片判断缺料认的库存要和 `+` 取料一致，不只是背包。
use mw_items::PlayerInv;
use mw_ui::lookup_dock::DockMode;
use mw_ui::{Data, Settings, Ui};
mod common;
#[allow(dead_code)]
mod dock_helpers;
use common::*;
use dock_helpers::*;

/// 四个铁锭放在某处时，齿轮卡片应显示材料齐全。
fn complete_when(put: impl Fn(&mut PlayerInv, mw_items::ItemStack)) {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (
        Ui::new((1100.0, 540.0), Settings::default()),
        PlayerInv::new(),
    );
    ui.enable_recipes();
    ui.open_inventory(true);
    ui.dock_mut()
        .show(w.items.id("gear").unwrap(), DockMode::HowToMake);
    assert!(texts(&ui, &d, &p).iter().any(|t| t == "缺少材料"));
    put(&mut p, stack(&w, "iron_ingot", 4));
    let shown = texts(&ui, &d, &p);
    assert!(shown.iter().any(|t| t == "材料齐全"), "{shown:?}");
}

#[test]
fn materials_already_in_the_crafting_grid_count() {
    complete_when(|p, s| p.grid.set(0, Some(s)));
}

#[test]
fn materials_in_the_offhand_count() {
    complete_when(|p, s| p.off.set(0, Some(s)));
}
