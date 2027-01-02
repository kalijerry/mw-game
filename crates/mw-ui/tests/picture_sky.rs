//! 无窗口实测鼠标、键盘、分组重置和存档兼容。入口按名称滚动，允许插入其他影视子页。
use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::settings::{picture::SkyDisc, ShaderTier};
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

fn open_sky() -> Menu {
    let mut settings = Settings::default();
    settings.select_preset(ShaderTier::Cinema);
    let mut menu = Menu::new((480., 720.), settings);
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 220., 4.);
    click(&mut menu, "open_sky", 220., 4.);
    menu
}

#[test]
fn keyboard_and_mouse_change_and_restore_sky() {
    let mut menu = open_sky();
    let original = menu.settings.sky;
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 1);
    assert_eq!(menu.settings.sky.enabled, Some(false));
    click(&mut menu, "sky_mode", 365., 24.);
    click(&mut menu, "sky_disc", 95., 24.);
    assert_eq!(menu.settings.sky.enabled, Some(true));
    assert_eq!(menu.settings.sky.disc, SkyDisc::Square);
    click(&mut menu, "sky_twilight", 350., 24.);
    assert!(menu.settings.sky.twilight > 200);
    assert_eq!(menu.settings.shaders, ShaderTier::Cinema);
    click(&mut menu, "undo", 220., 4.);
    assert_eq!(menu.settings.sky, original);
}

#[test]
fn independent_starlight_controls_survive_tier_and_json() {
    let mut menu = open_sky();
    press(&mut menu, Key::Down, 7);
    press(&mut menu, Key::Left, 1);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 1);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Left, 1);
    let p = menu.settings.sky;
    assert_eq!((p.stars, p.twinkle, p.galaxy), (95, 70, 95));
    menu.settings.select_preset(ShaderTier::Low);
    assert_eq!(
        Settings::from_json(&menu.settings.to_json()).unwrap().sky,
        p
    );
    assert_eq!(Settings::from_json("{}").unwrap().sky, Default::default());
}

#[test]
fn comfort_pauses_only_twinkle_and_preserves_settings() {
    let mut menu = open_sky();
    let original = menu.settings.sky;
    menu.settings.accessibility.comfort = true;
    let mut expected = original;
    expected.twinkle = 0;
    assert_eq!(menu.settings.shown_sky(), expected);
    let mut saved = Settings::from_json(&menu.settings.to_json()).unwrap();
    assert_eq!(saved.sky, original);
    saved.accessibility.comfort = false;
    assert_eq!(saved.shown_sky(), original);
}
