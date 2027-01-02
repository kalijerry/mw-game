//! 在窄屏菜单中实际调整水面，检查单项解锁、作用距离、回滚和换包。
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
    // 只点击没有被底栏遮挡的控件。
    let y = (0..32)
        .find_map(|_| {
            let mut list = DrawList::default();
            menu.draw(&mut list);
            let row = list.cmds.iter().rev().find_map(|c| match c {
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
fn water_lighting_switches_and_distance() {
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
    press(&mut menu, Key::Down, 26);
    for _ in 0..8 {
        press(&mut menu, Key::Right, 1);
        press(&mut menu, Key::Down, 1);
    }
    click(&mut menu, "water_range", 340.);
    let s = &mut menu.settings;
    let opts = s.water.optics;
    assert!(!opts.refraction && !opts.bending && !opts.sun && !opts.dispersion);
    assert!(!opts.from_above && !opts.from_below && !opts.beams && !opts.puddles);
    assert_ne!(opts.range, 40.);
    let snapshot = s.picture_snapshot();
    let pack = s.shader_pack.clone();
    s.select_pack("local:other");
    assert_eq!(s.water.optics, Default::default());
    s.select_pack(&pack);
    assert_eq!(s.water.optics, opts);
    s.water = Default::default();
    s.restore_picture(&snapshot);
    assert_eq!(s.water.optics, opts);
    assert_eq!(
        Settings::from_json(&s.to_json()).unwrap().water.optics,
        opts
    );
}
