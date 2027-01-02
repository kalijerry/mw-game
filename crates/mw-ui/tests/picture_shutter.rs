//! 快门页无头交互与防晕状态。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::picture::ShutterMode;
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, name: &str, x: f32) {
    let mut list = DrawList::default();
    menu.draw(&mut list);
    let label = tr(&format!("picture.name.{name}"));
    let y = list
        .cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { y, text, .. } if text.starts_with(&label) => Some(*y),
            _ => None,
        })
        .unwrap_or_else(|| panic!("未显示 {label}"));
    menu.event(&UiEvent::Move { x, y: y + 24. });
    menu.event(&UiEvent::Press {
        button: Button::Left,
        shift: false,
    });
    menu.event(&UiEvent::Release {
        button: Button::Left,
    });
}

#[test]
fn integration_uses_the_camera_and_respects_comfort() {
    let mut menu = Menu::new((480., 1600.), Settings::default());
    menu.page = Page::Settings;
    let before = menu.settings.shaders;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 1);
    press(&mut menu, Key::Down, 5);
    press(&mut menu, Key::Enter, 1);
    press(&mut menu, Key::Down, 17);
    press(&mut menu, Key::Right, 1);
    assert_eq!(menu.settings.shown_shutter(), ShutterMode::Motion);
    menu.settings.accessibility.comfort = true;
    assert_eq!(menu.settings.shown_shutter(), ShutterMode::Off);
    click(&mut menu, "shutter_mode", 380.);
    menu.settings.accessibility.comfort = false;
    assert_eq!(menu.settings.shown_shutter(), ShutterMode::Motion);
    click(&mut menu, "shutter_mode", 380.);
    assert_eq!(menu.settings.shown_shutter(), ShutterMode::Long);
    assert_eq!(menu.settings.shaders, before);
    assert_eq!(
        Settings::from_json(&menu.settings.to_json())
            .unwrap()
            .shown_shutter(),
        ShutterMode::Long
    );
}
