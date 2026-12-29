//! 配方卡片判断缺料认的库存要和 `+` 取料一致，不只是背包，也包含服务端同步的附近可用箱子。
use mw_items::PlayerInv;
use mw_ui::lookup_dock::DockMode;
use mw_ui::{Data, Key, Modifiers, Settings, Ui, UiAction, UiEvent};
use std::collections::BTreeMap;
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

#[test]
fn nearby_chest_stock_marks_card_and_enables_chain_craft() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (
        Ui::new((1100.0, 540.0), Settings::default()),
        PlayerInv::new(),
    );
    let ingot = w.items.id("iron_ingot").unwrap();
    let gear = w.items.id("gear").unwrap();
    ui.enable_recipes();
    ui.open_inventory(true);
    ui.dock_mut().show(gear, DockMode::HowToMake);

    // 只有附近箱子里有 4 个铁锭时：齿轮主配方卡不标缺料，写明“附近箱子里有”（第二张无序配方卡仍缺其他料）。
    ui.set_nearby_stock(BTreeMap::from([(ingot, 4)]));
    let shown = texts(&ui, &d, &p);
    let nearby_pos = shown
        .iter()
        .position(|t| t == "附近箱子里有")
        .expect("主配方卡应写明附近箱子里有");
    let shapeless_pos = shown
        .iter()
        .position(|t| t == "无序")
        .expect("页内第二张应为无序配方");
    assert!(
        !shown[..shapeless_pos].iter().any(|t| t == "缺少材料"),
        "主配方卡不应标缺料：{shown:?}"
    );
    assert!(nearby_pos < shapeless_pos, "{shown:?}");

    // 全屏配方查询页同样注明来自附近箱子。
    let mut full_ui = Ui::new((1100.0, 540.0), Settings::default());
    full_ui.set_nearby_stock(BTreeMap::from([(ingot, 4)]));
    full_ui.open_recipes(&d);
    if let mw_ui::Screen::Recipes(s) = &mut full_ui.screen {
        s.show(gear, mw_ui::recipe_view::Mode::HowToMake);
    }
    let full_shown = texts(&full_ui, &d, &p);
    assert!(
        !full_shown.iter().any(|t| t == "缺少材料"),
        "{full_shown:?}"
    );
    assert!(
        full_shown.iter().any(|t| t == "附近箱子里有"),
        "{full_shown:?}"
    );

    // 仅部分材料在附近箱子时仍标缺料。
    ui.set_nearby_stock(BTreeMap::from([(ingot, 2)]));
    let partial = texts(&ui, &d, &p);
    assert!(partial.iter().any(|t| t == "缺少材料"), "{partial:?}");
    assert!(!partial.iter().any(|t| t == "附近箱子里有"), "{partial:?}");

    // 随身已够时显示“材料齐全”而非“附近箱子里有”。
    ui.set_nearby_stock(BTreeMap::from([(ingot, 4)]));
    p.inv.set(9, Some(stack(&w, "iron_ingot", 4)));
    let own = texts(&ui, &d, &p);
    assert!(own.iter().any(|t| t == "材料齐全"), "{own:?}");
    assert!(!own.iter().any(|t| t == "附近箱子里有"), "{own:?}");

    // 空背包 + 附近箱子有原木时，配方卡一键连锁合成也能产出 `ChainCraft`。
    let mut chain_p = PlayerInv::new();
    let log = w.items.id("log").unwrap();
    let plank = w.items.id("plank").unwrap();
    ui.set_nearby_stock(BTreeMap::from([(log, 1)]));
    ui.dock_mut().show(plank, DockMode::HowToMake);
    let (hx, hy) = icon_at(&ui, &d, &chain_p, log, 250.0);
    ui.event(&UiEvent::Move { x: hx, y: hy }, &d, &mut chain_p, None);
    let actions = ui.event(
        &UiEvent::KeyMod {
            key: Key::ChainAutoCraft,
            mods: Modifiers::NONE,
        },
        &d,
        &mut chain_p,
        None,
    );
    assert!(
        actions
            .iter()
            .any(|a| matches!(a, UiAction::ChainCraft(spec) if !spec.steps.is_empty())),
        "应基于附近箱子规划出连锁合成：{actions:?}"
    );
}
