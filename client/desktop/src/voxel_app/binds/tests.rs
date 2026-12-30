use super::*;

fn walk() -> At {
    (Scene::Play, false)
}

fn go(b: &KeyBinds, key: KeyCode) -> Option<KeyCode> {
    translate(b, key, &format!("{key:?}"), &walk())
}

#[test]
fn rebound_keys_act_as_the_original_and_vacated_keys_do_nothing() {
    let mut b = KeyBinds::default();
    assert_eq!(go(&b, KeyCode::KeyW), Some(KeyCode::KeyW));
    b.rebind(Action::Forward, "ArrowUp");
    b.rebind(Action::ProbePanel, "F10");
    assert_eq!(go(&b, KeyCode::ArrowUp), Some(KeyCode::KeyW));
    assert_eq!(go(&b, KeyCode::F10), Some(KeyCode::F6));
    // 原键空出来：W 和 F6 不再触发。
    assert_eq!(go(&b, KeyCode::KeyW), None);
    assert_eq!(go(&b, KeyCode::F6), None);
    // 与动作无关的键原样放行。
    assert_eq!(go(&b, KeyCode::KeyT), Some(KeyCode::KeyT));
    assert_eq!(go(&b, KeyCode::Digit3), Some(KeyCode::Digit3));
}

#[test]
fn hotbar_chat_map_and_mouse_buttons_follow_their_bindings() {
    let mut b = KeyBinds::default();
    b.rebind(Action::Slot(0), "KeyK");
    b.rebind(Action::Map, "KeyN");
    b.rebind(Action::Chat, "Enter");
    assert_eq!(go(&b, KeyCode::KeyK), Some(KeyCode::Digit1));
    assert_eq!(go(&b, KeyCode::Digit1), None);
    assert_eq!(go(&b, KeyCode::KeyN), Some(KeyCode::KeyM));
    assert_eq!(go(&b, KeyCode::KeyM), None);
    // 默认的鼠标键认作攻击与使用，改到键盘键后键盘键也认。
    assert_eq!(
        pointer_action(&b, "MouseLeft", &walk()),
        Some(Action::Attack)
    );
    assert_eq!(
        pointer_action(&b, "MouseMiddle", &walk()),
        Some(Action::PickBlock)
    );
    b.rebind(Action::Attack, "KeyX");
    assert_eq!(pointer_action(&b, "KeyX", &walk()), Some(Action::Attack));
    assert_eq!(go(&b, KeyCode::KeyX), None);
    // 截图默认 F2，可改键。
    b.rebind(Action::Screenshot, "F10");
    assert_eq!(go(&b, KeyCode::F10), Some(KeyCode::F2));
    assert_eq!(go(&b, KeyCode::F2), None);
    // 鼠标键绑给走路时，翻成走路的原键。
    b.rebind(Action::Forward, "MouseMiddle");
    assert_eq!(mapped_key(&b, "MouseMiddle", &walk()), Some(KeyCode::KeyW));
    assert_eq!(mouse_name(winit::event::MouseButton::Other(7)), "Mouse7");
}

#[test]
fn chords_win_over_plain_keys_only_when_bound() {
    let mut b = KeyBinds::default();
    let chord = |key, name| translate(&b, key, name, &walk());
    // 没绑的组合落回单键：潜行时照样能走、Ctrl+Q 照样是丢出。
    assert_eq!(chord(KeyCode::KeyQ, "Ctrl+KeyQ"), Some(KeyCode::KeyQ));
    b.rebind(Action::Map, "Ctrl+KeyQ");
    let chord = |key, name| translate(&b, key, name, &walk());
    assert_eq!(chord(KeyCode::KeyQ, "Ctrl+KeyQ"), Some(KeyCode::KeyM));
    assert_eq!(chord(KeyCode::KeyQ, "KeyQ"), Some(KeyCode::KeyQ));
    // 解绑后原键失效。
    b.keymap_mut().unbind(&Action::Drop.id());
    assert_eq!(translate(&b, KeyCode::KeyQ, "KeyQ", &walk()), None);
}

#[test]
fn one_key_means_different_things_on_foot_and_in_flight() {
    let mut b = KeyBinds::default();
    b.rebind(Action::Dash, "KeyW");
    let fly = (Scene::Flight, true);
    assert_eq!(go(&b, KeyCode::KeyW), Some(KeyCode::KeyW));
    assert_eq!(
        translate(&b, KeyCode::KeyW, "KeyW", &fly),
        Some(KeyCode::AltLeft)
    );
}

#[test]
fn scene_only_actions_are_seen_only_in_their_scene() {
    let b = KeyBinds::default();
    let map = (Scene::Map, false);
    let debug = (Scene::Debug, false);
    let hit = |k: &str, at: &At| action_for(&b, k, at);
    assert_eq!(hit("Space", &walk()), Some(Action::Jump));
    assert_eq!(hit("Space", &map), Some(Action::MapRecenter));
    assert_eq!(hit("KeyG", &walk()), Some(Action::BlueprintCopy));
    let chunks = Action::Debug(mw_ui::keybinds::DebugCombo::ChunkBorders);
    assert_eq!(hit("KeyG", &debug), Some(chunks));
    assert_eq!(hit("Shift+KeyG", &walk()), Some(Action::BlueprintRotate));
    assert_eq!(hit("NumpadEnter", &walk()), Some(Action::ChatEnter));
    // 按着 F3 时别的键照常。
    assert_eq!(hit("KeyW", &debug), Some(Action::Forward));
}

#[test]
fn quick_zoom_tracks_the_pressed_binding_until_release() {
    let mut binds = KeyBinds::default();
    let raw = KeyCode::Comma;
    let fly = (Scene::Flight, true);
    assert_eq!(go(&binds, raw), Some(QUICK_ZOOM_KEY));
    assert_eq!(translate(&binds, raw, "Comma", &fly), Some(QUICK_ZOOM_KEY));
    assert_eq!(
        pointer_action(&binds, "MouseRight", &fly),
        Some(Action::Use)
    );

    let mut input = InputState::default();
    input.press(raw, QUICK_ZOOM_KEY);
    binds.rebind(Action::QuickZoom, "Period");
    assert_eq!(go(&binds, raw), Some(raw));
    assert_eq!(go(&binds, KeyCode::Period), Some(QUICK_ZOOM_KEY));
    assert_eq!(input.held_event(raw, false, false), Some(QUICK_ZOOM_KEY));

    input.press(KeyCode::Period, QUICK_ZOOM_KEY);
    input.clear();
    assert_eq!(input.held_event(KeyCode::Period, true, true), None);
}
