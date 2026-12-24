//! 场景按键提示：三档、隐藏界面、改键跟随、手柄键名。

use mw_keymap::{Ride, Scene};
use mw_ui::scene_hint::{hint_keys, SceneHint, HINT_SECS};
use mw_ui::settings::SceneHintMode;
use mw_ui::{Action, InputPromptMode, KeyBinds, PadBinds};

fn shown(h: &mut SceneHint, scene: &Scene, mode: SceneHintMode) -> bool {
    let flying = *scene == Scene::Flight;
    h.tick(0.016, scene, flying, mode, false, &KeyBinds::default());
    h.alpha(true).is_some()
}

#[test]
fn once_shows_each_scene_a_single_time() {
    let mut h = SceneHint::default();
    let mode = SceneHintMode::Once;
    assert!(shown(&mut h, &Scene::Play, mode));
    assert!(shown(&mut h, &Scene::Flight, mode));
    assert!(!shown(&mut h, &Scene::Play, mode));
    assert!(!shown(&mut h, &Scene::Flight, mode));
}

#[test]
fn every_shows_on_each_switch_and_fades_after_a_while() {
    let mut h = SceneHint::default();
    let mode = SceneHintMode::Every;
    let keys = KeyBinds::default();
    for _ in 0..2 {
        assert!(shown(&mut h, &Scene::Play, mode));
        assert!(shown(&mut h, &Scene::Flight, mode));
    }
    h.tick(HINT_SECS, &Scene::Flight, true, mode, false, &keys);
    assert_eq!(h.alpha(true), None);
}

#[test]
fn off_and_hidden_show_nothing_and_hidden_does_not_count() {
    let mut h = SceneHint::default();
    assert!(!shown(&mut h, &Scene::Play, SceneHintMode::Off));
    let keys = KeyBinds::default();
    h.tick(0.0, &Scene::Play, false, SceneHintMode::Once, true, &keys);
    assert_eq!(h.alpha(false), None);
    assert!(shown(&mut h, &Scene::Play, SceneHintMode::Once));
}

#[test]
fn a_scene_without_its_own_keys_stays_quiet() {
    let mut h = SceneHint::default();
    let tool = Scene::Tool("base:empty".into());
    assert!(!shown(&mut h, &tool, SceneHintMode::Every));
    for ride in [Ride::Ground, Ride::Water, Ride::Air] {
        assert!(shown(&mut h, &Scene::Vehicle(ride), SceneHintMode::Every));
    }
}

#[test]
fn fade_is_skipped_with_reduced_motion() {
    let mut h = SceneHint::default();
    let keys = KeyBinds::default();
    h.tick(0.0, &Scene::Play, false, SceneHintMode::Once, false, &keys);
    assert_eq!(h.alpha(true), Some(1.0));
    assert!(h.alpha(false).is_some_and(|a| a < 1.0));
}

#[test]
fn keys_follow_rebinding() {
    let mut keys = KeyBinds::default();
    let pad = PadBinds::default();
    let flight = |keys: &KeyBinds| {
        hint_keys(
            keys,
            &pad,
            InputPromptMode::KeyboardMouse,
            &Scene::Flight,
            true,
        )
    };
    let before = flight(&keys);
    assert_eq!(before.len(), 4);
    keys.rebind(Action::Dash, "KeyL");
    let after = flight(&keys);
    assert!(after.iter().any(|k| k.key == "L"), "{after:?}");
    assert_ne!(before, after);
    keys.rebind(Action::Dash, "");
    assert_eq!(flight(&keys).len(), 3);
}

#[test]
fn gamepad_mode_uses_pad_names() {
    let keys = KeyBinds::default();
    let pad = PadBinds::default();
    let got = hint_keys(&keys, &pad, InputPromptMode::Gamepad, &Scene::Play, false);
    assert!(!got.is_empty());
    assert!(got.iter().all(|k| !k.key.is_empty()), "{got:?}");
    let inventory = pad.button_of(Action::Inventory).map(|b| b.label());
    assert_eq!(got.first().map(|k| k.key.clone()), inventory);
}
