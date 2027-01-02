//! 无头窄屏，鼠标键盘调云层和光柱，核对切包、撤销和保存。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::picture::{QualityItem, QualityLevel};
use mw_ui::settings::ShaderTier;
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, name: &str, x: f32) {
    let label = tr(&format!("picture.name.{name}"));
    // 入口位置随其他影视子页变化。滚到可点击区，再找控件。
    let y = (0..32)
        .find_map(|_| {
            let mut list = DrawList::default();
            menu.draw(&mut list);
            let row = list.cmds.iter().rev().find_map(|c| match c {
                DrawCmd::Text { y, text, .. } if text.starts_with(&label) && (*y < 560.) => {
                    Some(*y)
                }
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
fn weather_clouds_can_be_overridden_and_saved() {
    let mut settings = Settings::default();
    settings.select_preset(ShaderTier::Top);
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    click(&mut menu, "open_clouds", 340.);
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 1);
    assert_eq!(
        menu.settings.quality_level(QualityItem::CloudsFog),
        QualityLevel::Cinema
    );
    assert_eq!(menu.settings.shaders, ShaderTier::Top);
    press(&mut menu, Key::Down, 1);
    for i in 1..7 {
        let previous = menu.settings.clouds.shape();
        press(&mut menu, Key::Right, 1);
        assert_eq!(menu.settings.clouds.style, i);
        assert_ne!(menu.settings.clouds.shape(), previous);
    }
    let shape = menu.settings.clouds.shape();
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Left, 5);
    assert_eq!(menu.settings.clouds.style, 7);
    assert_ne!(menu.settings.clouds.shape()[0], shape[0]);
    assert_eq!(menu.settings.clouds.shape()[1..], shape[1..]);
    press(&mut menu, Key::Down, 4);
    for order in [1, 2, 3, 4, 8] {
        press(&mut menu, Key::Right, 1);
        assert_eq!(menu.settings.clouds.orders, order);
    }
    press(&mut menu, Key::Down, 1);
    for _ in 0..3 {
        press(&mut menu, Key::Down, 1);
        press(&mut menu, Key::Right, 1);
    }
    click(&mut menu, "cloud_range", 340.);
    assert_ne!(menu.settings.clouds.km, 80);
    let s = &mut menu.settings;
    let prefs = s.clouds;
    assert!(!prefs.checkerboard && !prefs.guard && !prefs.stained);
    let saved = s.picture_snapshot();
    let pack = s.shader_pack.clone();
    s.select_pack("local:other");
    assert_eq!(s.clouds, Default::default());
    s.select_pack(&pack);
    assert_eq!(s.clouds, prefs);
    s.clouds = Default::default();
    s.restore_picture(&saved);
    assert_eq!(s.clouds, prefs);
    assert_eq!(Settings::from_json(&s.to_json()).unwrap().clouds, prefs);
}
