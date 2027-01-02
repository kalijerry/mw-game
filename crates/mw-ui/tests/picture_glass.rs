//! 在窄屏实际菜单内操作玻璃和冰，核对分组撤销和存盘。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, name: &str, x: f32) {
    let label = tr(&format!("picture.name.{name}"));
    let y = (0..24)
        .find_map(|_| {
            let mut list = DrawList::default();
            menu.draw(&mut list);
            let row = list.cmds.iter().find_map(|c| match c {
                DrawCmd::Text { y, text, .. } if text.starts_with(&label) && *y < 560. => Some(*y),
                _ => None,
            });
            if row.is_none() {
                press(menu, Key::Down, 1);
            }
            row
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
fn glass_controls_round_trip_and_undo() {
    let mut settings = Settings::default();
    settings.select_preset(mw_ui::settings::ShaderTier::Cinema);
    let before = settings.picture_snapshot();
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    click(&mut menu, "open_materials", 340.);

    press(&mut menu, Key::Down, 14);
    press(&mut menu, Key::Right, 1);
    assert_eq!(menu.settings.materials.glass_mode, Some(0));
    press(&mut menu, Key::Right, 2);
    assert_eq!(menu.settings.materials.glass_mode, Some(2));
    press(&mut menu, Key::Down, 1);
    click(&mut menu, "glass_reflection", 390.);
    assert!(menu.settings.materials.glass_reflection > 0.5);
    click(&mut menu, "glass_focus", 310.);
    assert_ne!(menu.settings.materials.glass_focus, 0.65);
    assert_eq!(menu.settings.materials.ice_focus, 0.8);
    click(&mut menu, "ice_focus", 340.);
    assert_ne!(menu.settings.materials.ice_focus, 0.8);
    let saved = Settings::from_json(&menu.settings.to_json()).unwrap();
    assert_eq!(saved.materials, menu.settings.materials);
    menu.settings.restore_picture(&before);
    assert_eq!(menu.settings.materials, Default::default());
}
