//! 在窄屏实际菜单内操作间接光，核对分组撤销和存盘。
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
fn indirect_light_controls_share_the_preview_and_save_path() {
    let mut settings = Settings::default();
    settings.select_preset(mw_ui::settings::ShaderTier::Cinema);
    let before = settings.picture_snapshot();
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    click(&mut menu, "open_gi", 340.);
    press(&mut menu, Key::Down, 5);
    press(&mut menu, Key::Right, 2);
    assert_eq!(menu.settings.gi.enabled, Some(true));
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Left, 1);
    assert_eq!(
        menu.settings.gi.occlusion,
        mw_ui::settings::picture::Occlusion::Screen
    );
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Left, 1);
    assert!(!menu.settings.gi.multi);
    press(&mut menu, Key::Down, 2);
    press(&mut menu, Key::Right, 1);
    assert!(menu.settings.gi.full);
    press(&mut menu, Key::Down, 1);
    click(&mut menu, "gi_samples", 170.);
    assert!((3..=8).contains(&menu.settings.gi.samples));
    let saved = Settings::from_json(&menu.settings.to_json()).unwrap();
    assert_eq!(saved.gi, menu.settings.gi);
    menu.settings.restore_picture(&before);
    assert_eq!(menu.settings.gi, Default::default());
    assert_eq!(menu.settings.shaders, saved.shaders);
    assert_eq!(Settings::from_json("{}").unwrap().gi, Default::default());
}

#[test]
fn clamps_saved_sampling_and_bleed() {
    let p = Settings::from_json(r#"{"gi":{"samples": 14, "bleed": 200}}"#)
        .unwrap()
        .gi;
    assert_eq!((p.samples, p.bleed), (8, 100));
}
