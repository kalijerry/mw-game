//! 轮盘、交互菜单、动作搜索。

use mw_items::PlayerInv;
use mw_keymap::{Ride, Scene};
use mw_ui::{Action, Button, Data, Key, Screen, Settings, Ui, UiAction, UiEvent};
mod common;
use common::*;

fn run(id: Action) -> Vec<UiAction> {
    vec![UiAction::Closed, UiAction::RunAction(id.id())]
}

fn send(ui: &mut Ui, ev: UiEvent) -> Vec<UiAction> {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.event(&ev, &d, &mut PlayerInv::new(), None)
}

/// 指向轮盘第几格：从正上方起顺时针。
fn aim(ui: &mut Ui, slot: usize) {
    let angle = slot as f32 / 8.0 * std::f32::consts::TAU;
    let (x, y) = (
        SIZE.0 / 2.0 + angle.sin() * 80.0,
        SIZE.1 / 2.0 - angle.cos() * 80.0,
    );
    send(ui, UiEvent::Move { x, y });
}

#[test]
fn releasing_the_wheel_runs_the_aimed_slot_or_just_closes() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    assert_eq!(ui.release_wheel(), vec![UiAction::Closed]);
    ui.open_wheel();
    aim(&mut ui, 2);
    assert_eq!(ui.release_wheel(), run(Action::Map));
    assert!(matches!(ui.screen, Screen::Hud));
    // 翻到第二页。
    ui.open_wheel();
    send(&mut ui, UiEvent::Scroll(1));
    aim(&mut ui, 0);
    assert_eq!(ui.release_wheel(), run(Action::SwapHands));
    assert!(ui.release_wheel().is_empty());
}

#[test]
fn dragging_swaps_slots_and_the_layout_is_kept_in_settings() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    aim(&mut ui, 0);
    let left = Button::Left;
    send(
        &mut ui,
        UiEvent::Press {
            button: left,
            shift: false,
        },
    );
    aim(&mut ui, 2);
    send(&mut ui, UiEvent::Release { button: left });
    let play = &ui.settings.wheels["play"];
    assert_eq!(play[0], Action::Map.id());
    assert_eq!(play[2], Action::Inventory.id());
    let again = Settings::from_json(&ui.settings.to_json()).unwrap();
    assert_eq!(again.wheels, ui.settings.wheels);
}

#[test]
fn right_click_assigns_an_action_to_a_slot() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_wheel();
    aim(&mut ui, 1);
    send(
        &mut ui,
        UiEvent::Press {
            button: Button::Right,
            shift: false,
        },
    );
    // 挑动作时松开轮盘键不关页面。
    assert!(ui.release_wheel().is_empty());
    for c in "截图".chars() {
        send(&mut ui, UiEvent::Char(c));
    }
    let out = send(&mut ui, UiEvent::Key(Key::Enter));
    assert!(out.contains(&UiAction::Closed));
    assert_eq!(ui.settings.wheels["play"][1], Action::Screenshot.id());
}

#[test]
fn palette_search_runs_the_match_and_menu_takes_number_keys() {
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.open_palette();
    for c in "地图".chars() {
        send(&mut ui, UiEvent::Char(c));
    }
    assert_eq!(send(&mut ui, UiEvent::Key(Key::Enter)), run(Action::Map));

    let entries = vec![
        mw_ui::interact_entry(Action::Use, "key.interact.use"),
        mw_ui::interact_entry(Action::PickBlock, "key.interact.pick"),
    ];
    ui.open_interact("熔炉".into(), entries);
    let out = send(&mut ui, UiEvent::Key(Key::Number(2)));
    assert_eq!(out, run(Action::PickBlock));
}

#[test]
fn each_scene_keeps_its_own_wheel_and_the_palette_lists_only_what_works_there() {
    let car = Scene::Vehicle(Ride::Ground);
    let mut ui = Ui::new(SIZE, Settings::default());
    ui.set_key_scene(car.clone(), false);
    ui.open_wheel();
    aim(&mut ui, 0);
    let left = Button::Left;
    send(
        &mut ui,
        UiEvent::Press {
            button: left,
            shift: false,
        },
    );
    aim(&mut ui, 2);
    // 开着轮盘时下了车，摆法仍记在车上。
    ui.set_key_scene(Scene::Play, false);
    send(&mut ui, UiEvent::Release { button: left });
    assert_eq!(ui.settings.wheels["ground"][0], Action::Map.id());
    assert!(!ui.settings.wheels.contains_key("play"));

    let search = |ui: &mut Ui, text: &str| {
        ui.open_palette();
        for c in text.chars() {
            send(ui, UiEvent::Char(c));
        }
        send(ui, UiEvent::Key(Key::Enter))
    };
    // 丢物品是步行动作，车上搜不到；地图是全局的，搜得到。
    assert_eq!(search(&mut ui, "丢"), run(Action::Drop));
    ui.set_key_scene(car, false);
    assert!(search(&mut ui, "丢").is_empty());
    ui.screen = Screen::Hud;
    assert_eq!(search(&mut ui, "地图"), run(Action::Map));
}
