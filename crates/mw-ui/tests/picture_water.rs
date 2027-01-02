//! 在窄屏菜单中实际调整水面，检查单项解锁、分区、回滚和换包。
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
    // 入口位置随其他影视子页变化。滚到可点击区，再从下往上找同名水域滑条。
    let y = (0..32)
        .find_map(|_| {
            let mut list = DrawList::default();
            menu.draw(&mut list);
            let row = list.cmds.iter().rev().find_map(|c| match c {
                DrawCmd::Text { y, text, .. }
                    if text.starts_with(&label) && (name != "open_water" || *y < 560.) =>
                {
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
fn cinematic_water_has_three_independent_profiles() {
    let mut settings = Settings::default();
    settings.select_preset(ShaderTier::Top);
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    click(&mut menu, "open_water", 340.);
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 1);
    assert_eq!(
        menu.settings.quality_level(QualityItem::Water),
        QualityLevel::Cinema
    );
    assert_eq!(menu.settings.shaders, ShaderTier::Top);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 1);
    assert!(!menu.settings.water.parallax);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 5);
    assert_ne!(menu.settings.water.profiles[0][0], 1.);
    press(&mut menu, Key::Down, 8);
    press(&mut menu, Key::Right, 1);
    assert_eq!(menu.settings.water.profiles[1][0], 1.05);
    press(&mut menu, Key::Down, 15);
    click(&mut menu, "water_scattering", 340.);
    let s = &mut menu.settings;
    assert_ne!(s.water.profiles[2][7], 1.);
    assert_eq!(s.water.profiles[2][0], 1.);
    let saved = s.picture_snapshot();
    let prefs = s.water;
    let pack = s.shader_pack.clone();
    s.select_pack("local:other");
    assert_eq!(s.water, Default::default());
    s.select_pack(&pack);
    assert_eq!(s.water, prefs);
    s.water = Default::default();
    s.restore_picture(&saved);
    assert_eq!(s.water, prefs);
    assert_eq!(Settings::from_json(&s.to_json()).unwrap().water, prefs);
}
