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
    let mut list = DrawList::default();
    menu.draw(&mut list);
    let label = tr(&format!("picture.name.{name}"));
    // 最下面的河流分区和上面的湖泊有同名滑条。
    let y = list
        .cmds
        .iter()
        .rev()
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
fn cinematic_water_has_three_independent_profiles() {
    let mut settings = Settings::default();
    settings.select_preset(ShaderTier::Top);
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Down, 10);
    press(&mut menu, Key::Enter, 1);
    press(&mut menu, Key::Down, 9);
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
