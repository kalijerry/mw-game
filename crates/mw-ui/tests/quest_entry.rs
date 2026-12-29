//! 背包左上角的任务书按钮，和章节栏按组收放。

mod common;

use common::*;
use mw_items::{ItemStack, PlayerInv};
use mw_ui::quests::{Layer, Progress, Snapshot};
use mw_ui::{Button, Data, DrawCmd, DrawList, Screen, Settings, Ui, UiAction, UiEvent};

const BOOK: &str = r#"{
 "chapters": [
  {"id": "base:a", "title": "起步", "group": "底座", "order": 0},
  {"id": "base:b", "title": "电气时代：铝", "group": "电气时代", "order": 1}
 ],
 "quests": [
  {"id": "base:one", "chapter": "base:a", "title": "原木", "pos": [0, 0], "tasks": [{"type": "check"}]},
  {"id": "base:two", "chapter": "base:b", "title": "铝锭", "pos": [0, 0], "tasks": [{"type": "check"}]}
 ]
}"#;

fn ui(settings: Settings) -> Ui {
    let mut ui = Ui::new((960.0, 600.0), settings);
    ui.set_quests(&Snapshot {
        revision: 1,
        player: 1,
        book: Some(Layer::from_json(BOOK).unwrap()),
        progress: Progress::default(),
        can_edit: false,
        advancements: None,
        stats: None,
    });
    ui
}

fn click(ui: &mut Ui, world: &World, player: &mut PlayerInv, x: f32, y: f32) -> Vec<UiAction> {
    let data = Data {
        items: &world.items,
        recipes: &world.recipes,
    };
    ui.event(&UiEvent::Move { x, y }, &data, player, None);
    let press = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    let mut out = ui.event(&press, &data, player, None);
    let release = UiEvent::Release {
        button: Button::Left,
    };
    out.extend(ui.event(&release, &data, player, None));
    out
}

/// 写着这几个字的位置。
fn find(ui: &Ui, world: &World, player: &PlayerInv, label: &str) -> Option<(f32, f32)> {
    let data = Data {
        items: &world.items,
        recipes: &world.recipes,
    };
    let mut out = DrawList::default();
    ui.draw(&data, player, None, &mut out);
    out.cmds.iter().rev().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x + 2.0, *y + 4.0)),
        _ => None,
    })
}

#[test]
fn the_inventory_button_opens_the_quest_book_and_keeps_the_held_item() {
    let world = world();
    let mut player = PlayerInv::new();
    let mut ui = ui(Settings::default());
    ui.open_inventory(false);
    let item = world.items.id("workbench").unwrap();
    player.cursor.0 = Some(ItemStack::new(item, 3));
    let r = ui.quest_button_rect().expect("背包上有任务书按钮");
    let acts = click(&mut ui, &world, &mut player, r.x + 4.0, r.y + 4.0);
    assert!(matches!(ui.screen, Screen::Quests));
    assert!(!acts.iter().any(|a| matches!(a, UiAction::Drop(_))));
    assert!(player.cursor.0.is_none());
    assert_eq!(player.inv.count(item), 3);
}

#[test]
fn no_button_without_a_quest_book() {
    let mut ui = Ui::new((960.0, 600.0), Settings::default());
    ui.open_inventory(false);
    assert!(ui.quest_button_rect().is_none());
}

#[test]
fn groups_fold_and_the_choice_is_saved() {
    let world = world();
    let mut player = PlayerInv::new();
    let mut ui = ui(Settings::default());
    assert!(ui.open_quests());
    // 默认只展开当前章节所在的组。
    assert!(find(&ui, &world, &player, "起步").is_some());
    assert!(find(&ui, &world, &player, "铝").is_none());

    let (x, y) = find(&ui, &world, &player, "电气时代").unwrap();
    let acts = click(&mut ui, &world, &mut player, x, y);
    assert!(acts.contains(&UiAction::QuestTracked));
    // 组里的章节名省掉重复的组名。
    assert!(find(&ui, &world, &player, "铝").is_some());
    let saved = ui.settings.quest_groups.clone().unwrap();
    assert_eq!(saved, ["底座", "电气时代"]);

    let (x, y) = find(&ui, &world, &player, "底座").unwrap();
    click(&mut ui, &world, &mut player, x, y);
    assert!(find(&ui, &world, &player, "起步").is_none());

    let mut again = self::ui(ui.settings.clone());
    assert!(again.open_quests());
    assert!(find(&again, &world, &player, "起步").is_none());
    assert!(find(&again, &world, &player, "铝").is_some());
}
