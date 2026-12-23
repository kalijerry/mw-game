//! 工艺树视图升级与 BOM 提示格式化器单测。

use std::rc::Rc;

use mw_items::bom::{solve_targets, BomOptions, BomTarget, IngredientPool, StockSource};
use mw_items::flow::{FlowBook, Res};
use mw_items::{
    GroupMode, Inventory, ItemRegistry, ItemStack, Kind, PreferredRecipe, Recipe, RecipeRegistry,
};

use super::bom_tip::{expand_chain_group, format_bom_tooltip, TipTone};
use super::chain::{buttons, Control};
use super::{FlowView, ViewMode};
use crate::draw::{DrawCmd, DrawList};
use crate::input::{Button, UiEvent};
use crate::ui_audio::UiSound;

fn sample_fixture() -> (ItemRegistry, RecipeRegistry, Rc<FlowBook>) {
    let json = r#"{"items":[
        {"key":"iron_ore","name":"Iron Ore","category":"material"},
        {"key":"iron_ingot","name":"Iron Ingot","category":"material"},
        {"key":"iron_plate","name":"Iron Plate","category":"material"},
        {"key":"machine_hull","name":"Machine Hull","category":"device"}
    ]}"#;
    let items = ItemRegistry::from_json(json).unwrap();
    let mut recipes = RecipeRegistry::default();
    let id = |k: &str| items.id(k).unwrap();
    recipes
        .add(Recipe {
            id: "smelt_ingot".into(),
            station: "smelter".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_ore"), 1)],
                time_ms: 1000,
                energy: 20,
            },
            output: ItemStack::new(id("iron_ingot"), 1),
        })
        .unwrap();
    recipes
        .add(Recipe {
            id: "hand_plate".into(),
            station: "workbench".into(),
            kind: Kind::Shapeless(vec![id("iron_ingot"), id("iron_ingot")]),
            output: ItemStack::new(id("iron_plate"), 1),
        })
        .unwrap();
    recipes
        .add(Recipe {
            id: "press_plate".into(),
            station: "press".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_ingot"), 1)],
                time_ms: 500,
                energy: 30,
            },
            output: ItemStack::new(id("iron_plate"), 1),
        })
        .unwrap();
    recipes
        .add(Recipe {
            id: "mk_hull".into(),
            station: "assembler".into(),
            kind: Kind::Process {
                inputs: vec![ItemStack::new(id("iron_plate"), 4)],
                time_ms: 2000,
                energy: 80,
            },
            output: ItemStack::new(id("machine_hull"), 1),
        })
        .unwrap();
    let book = Rc::new(FlowBook::new(&items, &recipes, &[]));
    (items, recipes, book)
}

#[test]
fn toggles_between_tree_and_flat_bom_view_and_reuse_held() {
    let (items, _, book) = sample_fixture();
    let target = Res::Item(items.id("machine_hull").unwrap());
    let size = (960.0, 640.0);
    let mut view = FlowView::new(book, &target, size).unwrap();
    let inv = Inventory::new(36);

    assert_eq!(view.view_mode(), ViewMode::Tree);
    let (_, mode_btn) = buttons(size, false, ViewMode::Tree, 0)
        .into_iter()
        .find(|(c, _)| *c == Control::ViewMode)
        .unwrap();
    view.event(
        &UiEvent::Move {
            x: mode_btn.x + 4.0,
            y: mode_btn.y + 4.0,
        },
        &inv,
    );
    assert!(!view.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false
        },
        &inv
    ));
    assert_eq!(view.view_mode(), ViewMode::FlatBom);
    assert!(view.take_sounds().contains(&UiSound::Tab));

    let mut out = DrawList::default();
    view.draw(&items, &inv, &mut out);
    assert!(out.cmds.iter().any(|c| matches!(c, DrawCmd::Text { .. })));

    let (_, reuse_btn) = buttons(size, false, ViewMode::FlatBom, 0)
        .into_iter()
        .find(|(c, _)| *c == Control::ReuseHeld)
        .unwrap();
    view.event(
        &UiEvent::Move {
            x: reuse_btn.x + 4.0,
            y: reuse_btn.y + 4.0,
        },
        &inv,
    );
    view.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &inv,
    );
    assert!(!view.reuse_held());
    assert!(view.take_sounds().contains(&UiSound::Toggle(false)));
}

#[test]
fn clicking_node_opens_picker_and_updates_preferred_recipe() {
    let (items, _, book) = sample_fixture();
    let plate_id = items.id("iron_plate").unwrap();
    let target = Res::Item(items.id("machine_hull").unwrap());
    let size = (960.0, 640.0);
    let mut view = FlowView::new(Rc::clone(&book), &target, size).unwrap();
    let inv = Inventory::new(36);
    let scene = view.scene(&inv);
    let plate_res = book.id(&Res::Item(plate_id)).unwrap();
    let (_, card_rect) = scene
        .layout
        .cards
        .iter()
        .find(|&&(at, _)| scene.graph.nodes[at].res == plate_res)
        .copied()
        .unwrap();
    let on_screen = super::draw::screen(scene.camera, card_rect);

    // Click iron_plate card -> opens in-place recipe picker.
    view.event(
        &UiEvent::Move {
            x: on_screen.x + 50.0,
            y: on_screen.y + 30.0,
        },
        &inv,
    );
    view.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &inv,
    );
    assert!(view.picker.is_some());

    // Pick second recipe (`press_plate`, index 1) inside the picker popover.
    let panel = view.picker.as_ref().unwrap().rect(&book, size);
    let row1_y = panel.y + 26.0 + 4.0 + 30.0 + 10.0;
    view.event(
        &UiEvent::Move {
            x: panel.x + 20.0,
            y: row1_y,
        },
        &inv,
    );
    view.event(
        &UiEvent::Press {
            button: Button::Left,
            shift: false,
        },
        &inv,
    );

    assert!(view.picker.is_none());
    assert!(view.take_preferred_changed());
    assert_eq!(
        view.preferred().get("iron_plate").map(String::as_str),
        Some("press_plate")
    );
    let bom = view.bom_summary(&items, &IngredientPool::new());
    let ore = bom
        .raw_materials
        .iter()
        .find(|r| r.item_key == "iron_ore")
        .unwrap();
    assert_eq!(
        ore.need, 4,
        "switching to press_plate halves iron_ore requirement from 8 to 4"
    );
}

#[test]
fn bom_tooltip_formats_normal_and_shift_diff_modes_and_expands_chain() {
    let (items, recipes, book) = sample_fixture();
    let mut pool = IngredientPool::new();
    pool.add_item(StockSource::PlayerMain, "iron_ore", 3);
    let summary = solve_targets(
        &book,
        &items,
        &[BomTarget::new("machine_hull", 1)],
        &PreferredRecipe::new(),
        &pool,
        BomOptions::default(),
    );
    let normal = format_bom_tooltip(&summary, false);
    assert!(normal
        .iter()
        .any(|l| l.tone == TipTone::Normal && l.text.contains('8')));
    assert!(!normal.iter().any(|l| l.text.contains("3/8")));

    let diff = format_bom_tooltip(&summary, true);
    assert!(diff
        .iter()
        .any(|l| l.tone == TipTone::Warn && l.text.contains("3/8") && l.text.contains('5')));

    let mut pref = PreferredRecipe::new();
    pref.insert("iron_plate".into(), "press_plate".into());
    let hull_recipe = recipes.get("mk_hull").unwrap();
    let chain = expand_chain_group(&book, hull_recipe, &pref);
    assert_eq!(chain.mode, GroupMode::ChainMode);
    assert!(chain.entries.iter().any(|e| matches!(e, mw_items::BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == "mk_hull")));
    assert!(chain.entries.iter().any(|e| matches!(e, mw_items::BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == "press_plate")));
    assert!(chain.entries.iter().any(|e| matches!(e, mw_items::BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == "smelt_ingot")));
}
