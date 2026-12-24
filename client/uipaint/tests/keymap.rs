//! 验证物理键名到 egui 按键的映射覆盖常见符号键，且无法映射的绑定不会回退触发默认键。

use egui::{Event, Key, Modifiers};
use mw_uipaint::{KeyMap, Translator};

fn key_event(key: Key) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

#[test]
fn defaults_match_standard_inventory_recipe_and_swap_keys() {
    let km = KeyMap::default();
    assert_eq!(km.inventory, Some(Key::E));
    assert_eq!(km.recipes, Some(Key::K));
    assert_eq!(km.swap_hands, Some(Key::F));

    let mut t = Translator::new(1.0);
    assert_eq!(
        t.translate(
            &[key_event(Key::E), key_event(Key::K), key_event(Key::F)],
            0.0,
            false
        ),
        vec![
            mw_ui::UiEvent::Key(mw_ui::Key::Inventory),
            mw_ui::UiEvent::Key(mw_ui::Key::Recipes),
            mw_ui::UiEvent::Key(mw_ui::Key::SwapHands),
        ]
    );
}

#[test]
fn symbol_navigation_numpad_letter_digit_and_function_keys_map_properly() {
    let symbols = [
        ("BracketLeft", Key::OpenBracket),
        ("BracketRight", Key::CloseBracket),
        ("Backslash", Key::Backslash),
        ("Semicolon", Key::Semicolon),
        ("Quote", Key::Quote),
        ("Backquote", Key::Backtick),
        ("Comma", Key::Comma),
        ("Period", Key::Period),
        ("Slash", Key::Slash),
        ("Minus", Key::Minus),
        ("Equal", Key::Equals),
        ("Space", Key::Space),
        ("Tab", Key::Tab),
        ("Insert", Key::Insert),
        ("Delete", Key::Delete),
        ("Home", Key::Home),
        ("End", Key::End),
        ("PageUp", Key::PageUp),
        ("PageDown", Key::PageDown),
        ("ArrowUp", Key::ArrowUp),
        ("ArrowDown", Key::ArrowDown),
        ("ArrowLeft", Key::ArrowLeft),
        ("ArrowRight", Key::ArrowRight),
        ("Numpad0", Key::Num0),
        ("Numpad9", Key::Num9),
        ("KeyA", Key::A),
        ("KeyZ", Key::Z),
        ("Digit0", Key::Num0),
        ("Digit9", Key::Num9),
        ("F1", Key::F1),
        ("F35", Key::F35),
    ];
    for (name, expected) in symbols {
        let km = KeyMap::from_names(name, "KeyU", "KeyF");
        assert_eq!(km.inventory, Some(expected), "failed to map {name}");
    }

    let mut t = Translator::new(1.0);
    t.keys = KeyMap::from_names("BracketLeft", "Semicolon", "Backquote");
    assert_eq!(
        t.translate(
            &[
                key_event(Key::OpenBracket),
                key_event(Key::Semicolon),
                key_event(Key::Backtick),
            ],
            0.0,
            false
        ),
        vec![
            mw_ui::UiEvent::Key(mw_ui::Key::Inventory),
            mw_ui::UiEvent::Key(mw_ui::Key::Recipes),
            mw_ui::UiEvent::Key(mw_ui::Key::SwapHands),
        ]
    );
    assert!(
        t.translate(
            &[key_event(Key::E), key_event(Key::U), key_event(Key::F)],
            0.0,
            false
        )
        .is_empty(),
        "改键后原默认 E/U/F 不应再触发动作"
    );
}

#[test]
fn non_keyboard_or_unknown_names_do_not_fall_back_to_defaults() {
    let km = KeyMap::from_names("MouseBack", "ShiftLeft", "ControlLeft");
    assert_eq!(km.inventory, None);
    assert_eq!(km.recipes, None);
    assert_eq!(km.swap_hands, None);

    let mut t = Translator::new(1.0);
    t.keys = km;
    assert!(
        t.translate(
            &[key_event(Key::E), key_event(Key::U), key_event(Key::F)],
            0.0,
            false
        )
        .is_empty(),
        "鼠标键或修饰键绑定不应静默回退到 E/U/F"
    );

    let weird = KeyMap::from_names("KeyLeft", "F99", "");
    assert_eq!(weird.inventory, None);
    assert_eq!(weird.recipes, None);
    assert_eq!(weird.swap_hands, None);
}

fn key_mod(key: Key, shift: bool, ctrl: bool, alt: bool) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers {
            shift,
            ctrl,
            alt,
            ..Modifiers::NONE
        },
    }
}

#[test]
fn window_lookup_chords_rebinds_and_all_event_modifiers_propagate() {
    use egui::{MouseWheelUnit, PointerButton, Pos2, TouchPhase};
    use mw_ui::{Button, KeyBinds, LookupAction, Modifiers as UiMods, UiEvent};

    let mut binds = KeyBinds::default();
    let mut t = Translator::new(1.0);
    t.keys = KeyMap::from_binds(&binds, true);
    t.window_open = true;

    let out = t.translate(
        &[
            key_mod(Key::A, false, false, false),
            key_mod(Key::A, true, false, false),
            key_mod(Key::A, true, true, false),
            key_mod(Key::R, false, false, false),
            key_mod(Key::U, false, false, false),
            key_mod(Key::C, true, false, false),
            key_mod(Key::O, false, true, false),
            key_mod(Key::Backspace, false, false, false),
            key_mod(Key::Backspace, true, false, false),
        ],
        0.0,
        false,
    );
    let keys: Vec<_> = out.iter().filter_map(|e| e.key_info()).collect();
    assert_eq!(
        keys,
        vec![
            (mw_ui::Key::BookmarkToggle, UiMods::NONE),
            (mw_ui::Key::BookmarkSaveRecipe, UiMods::shift_only(true)),
            (
                mw_ui::Key::BookmarkSaveChain,
                UiMods {
                    shift: true,
                    ctrl: true,
                    alt: false
                }
            ),
            (mw_ui::Key::LookupRecipes, UiMods::NONE),
            (mw_ui::Key::LookupUses, UiMods::NONE),
            (mw_ui::Key::ChainAutoCraft, UiMods::shift_only(true)),
            (
                mw_ui::Key::ToggleRecipeOverlay,
                UiMods {
                    shift: false,
                    ctrl: true,
                    alt: false
                }
            ),
            (mw_ui::Key::LookupBack, UiMods::NONE),
            (mw_ui::Key::LookupForward, UiMods::shift_only(true)),
        ]
    );

    // 玩家改键后，mw-uipaint 立即映射新组合键，且旧键不再生效。
    binds.rebind_lookup(LookupAction::BookmarkToggle, "Alt+KeyB");
    t.keys = KeyMap::from_binds(&binds, true);
    assert!(t.translate(&[key_event(Key::A)], 0.0, false).is_empty());
    let rebound = t.translate(&[key_mod(Key::B, false, false, true)], 0.0, false);
    assert_eq!(
        rebound,
        vec![UiEvent::KeyMod {
            key: mw_ui::Key::BookmarkToggle,
            mods: UiMods {
                shift: false,
                ctrl: false,
                alt: true
            }
        }]
    );

    // Press 与 Scroll 准确透传 Shift/Ctrl/Alt，鼠标侧键映射历史前进/后退。
    let all_mods = Modifiers {
        shift: true,
        ctrl: true,
        alt: true,
        ..Modifiers::NONE
    };
    let ui_all = UiMods {
        shift: true,
        ctrl: true,
        alt: true,
    };
    let pointer_and_wheel = t.translate(
        &[
            Event::PointerButton {
                pos: Pos2::new(10.0, 20.0),
                button: PointerButton::Primary,
                pressed: true,
                modifiers: all_mods,
            },
            Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                phase: TouchPhase::Move,
                delta: egui::vec2(0.0, -1.0),
                modifiers: all_mods,
            },
            Event::PointerButton {
                pos: Pos2::new(10.0, 20.0),
                button: PointerButton::Extra1,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos: Pos2::new(10.0, 20.0),
                button: PointerButton::Extra2,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
        ],
        1.0,
        false,
    );
    assert_eq!(
        pointer_and_wheel[1].press_info(),
        Some((Button::Left, ui_all))
    );
    assert_eq!(pointer_and_wheel[2].scroll_info(), Some((1, ui_all)));
    assert_eq!(pointer_and_wheel[3], UiEvent::Key(mw_ui::Key::LookupBack));
    assert_eq!(
        pointer_and_wheel[4],
        UiEvent::Key(mw_ui::Key::LookupForward)
    );
}

#[test]
fn a_rebound_inventory_key_beats_a_window_default() {
    use mw_ui::{Action, KeyBinds, UiEvent};

    let mut binds = KeyBinds::default();
    binds.rebind(Action::Inventory, "KeyR");
    let mut t = Translator::new(1.0);
    t.keys = KeyMap::from_binds(&binds, true);
    t.window_open = true;
    assert_eq!(
        t.translate(&[key_event(Key::R)], 0.0, false),
        vec![UiEvent::Key(mw_ui::Key::Inventory)]
    );
}
