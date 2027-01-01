//! 无窗口实测鼠标、键盘、分组重置和存档兼容。入口按名称滚动，允许插入其他影视子页。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::ShaderTier;
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn press(menu: &mut Menu, key: Key, count: usize) {
    for _ in 0..count {
        menu.event(&UiEvent::Key(key));
    }
}

fn click(menu: &mut Menu, key: &str, x: f32, dy: f32) {
    let title = tr(&format!("picture.name.{key}"));
    for _ in 0..45 {
        let mut list = DrawList::default();
        menu.draw(&mut list);
        let y = list.cmds.iter().find_map(|cmd| match cmd {
            DrawCmd::Text { y, text, .. }
                if text.starts_with(&title) && (100.0..550.0).contains(&(*y + dy)) =>
            {
                Some(*y + dy)
            }
            _ => None,
        });
        if let Some(y) = y {
            menu.event(&UiEvent::Move { x, y });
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
    panic!("未找到可点击控件 {title}");
}

fn open_lamps() -> Menu {
    let mut settings = Settings::default();
    settings.select_preset(ShaderTier::Cinema);
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    click(&mut menu, "open_cinema", 220., 4.);
    click(&mut menu, "open_lamps", 220., 4.);
    menu
}

#[test]
fn controls_and_undo_act_on_the_lamp_page() {
    let mut menu = open_lamps();
    let original = menu.settings.lamps;
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 1);
    assert_eq!(menu.settings.lamps.enabled, Some(false));
    click(&mut menu, "lamps_mode", 365., 24.);
    click(&mut menu, "lamps_shapes", 95., 24.);
    assert_eq!(menu.settings.lamps.enabled, Some(true));
    assert!(!menu.settings.lamps.shapes);
    click(&mut menu, "lamps_saturation", 350., 24.);
    assert!(menu.settings.lamps.saturation > 130);
    click(&mut menu, "undo", 220., 4.);
    assert_eq!(menu.settings.lamps, original);
}

#[test]
fn per_pack_controls_round_trip_without_saving_comfort_override() {
    let mut menu = open_lamps();
    press(&mut menu, Key::Down, 7);
    for _ in 0..4 {
        press(&mut menu, Key::Left, 1);
        press(&mut menu, Key::Down, 1);
    }
    let p = menu.settings.lamps;
    assert!(!p.receivers && !p.mask);
    assert_eq!((p.flicker, p.sparks), (35, 3));
    menu.settings.accessibility.comfort = true;
    assert_eq!(menu.settings.shown_lamps().sparks, 0);
    assert_eq!(menu.settings.shown_lamps().flicker, 0);
    menu.settings.select_pack("test:other");
    assert_ne!(menu.settings.lamps, p);
    let mut s = Settings::from_json(&menu.settings.to_json()).unwrap();
    s.select_pack(mw_ui::settings::picture::BUILTIN_PACK);
    s.accessibility.comfort = false;
    assert_eq!(s.shown_lamps(), p);
    assert_eq!(Settings::from_json("{}").unwrap().lamps, Default::default());
}
