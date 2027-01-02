//! 无窗口操作摄像机子页，并检查原有画质、颗粒和自定义偏好。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::picture::{TapeControls, TapePrefs};
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, name: &str, x: f32) {
    let label = tr(&format!("picture.name.{name}"));
    for _ in 0..32 {
        let mut list = DrawList::default();
        menu.draw(&mut list);
        if let Some(y) = list.cmds.iter().find_map(|c| match c {
            DrawCmd::Text { y, text, .. } if text.starts_with(&label) && *y < 560. => Some(*y),
            _ => None,
        }) {
            menu.event(&UiEvent::Move { x, y: y + 24. });
            menu.event(&UiEvent::Press {
                button: Button::Left,
                shift: false,
            });
            menu.event(&UiEvent::Release {
                button: Button::Left,
            });
            return;
        }
        press(menu, Key::Down, 1);
    }
    panic!("未显示 {label}");
}

#[test]
fn tape_can_be_tuned_without_switching_quality() {
    let mut menu = Menu::new((480., 720.), Settings::default());
    menu.page = Page::Settings;
    menu.settings.look.film_grain = 0.37;
    let quality = menu.settings.shaders;
    let original = menu.settings.picture_snapshot();
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 3);
    click(&mut menu, "open_tape", 340.);
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 6);
    let before = menu.settings.shown_tape();
    assert_eq!(menu.settings.tape.mode, 6);
    assert!(before.hz50 && before.interlace > 0 && before.dropout > 0);
    click(&mut menu, "tape_smear", 365.);
    let s = &mut menu.settings;
    assert_eq!(s.tape.mode, 7);
    let user = s.shown_tape();
    assert_ne!(user.smear, before.smear);
    assert_eq!(
        user,
        TapeControls {
            smear: user.smear,
            ..before
        }
    );
    assert_eq!(s.shaders, quality);
    assert_eq!(s.look.film_grain, 0.37);
    s.accessibility.comfort = true;
    assert_eq!(
        s.shown_tape(),
        TapeControls {
            dropout: 0,
            interlace: 0,
            ..user
        }
    );
    let mut saved = Settings::from_json(&s.to_json()).unwrap();
    saved.accessibility.comfort = false;
    assert_eq!(saved.shown_tape(), user);
    s.restore_picture(&original);
    assert_eq!(s.tape, TapePrefs::default());
}

#[test]
fn profiles_are_distinct_and_legacy_saves_stay_off() {
    let mut s = Settings::from_json("{}").unwrap();
    assert_eq!(s.shown_tape(), TapeControls::default());
    let mut profiles = vec![];
    for mode in 1..=6 {
        s.tape.mode = mode;
        let profile = s.shown_tape();
        assert!(!profiles.contains(&profile));
        assert_ne!(profile, TapeControls::default());
        profiles.push(profile);
    }
    s.tape.mode = 8;
    s.tape.custom.shot = 250;
    s.tape.custom.chroma = 9;
    let loaded = Settings::from_json(&s.to_json()).unwrap();
    assert_eq!(loaded.shown_tape(), TapeControls::default());
    assert_eq!(loaded.tape.custom.shot, 100);
    assert_eq!(loaded.tape.custom.chroma, 2);
}
