//! 在窄屏实际菜单内操作四个分页，核对拍照辅助和应用前后对比。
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
fn four_tabs_share_one_preview() {
    let mut menu = Menu::new((480., 720.), Settings::default());
    menu.page = Page::Settings;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 1);
    click(&mut menu, "open_camera", 210.);
    click(&mut menu, "photo_histogram", 350.);
    assert!(menu.settings.camera.photo_histogram);
    assert!(!menu.settings.camera.histogram_metering);
    click(&mut menu, "compare", 240.);
    assert!(!menu.settings.camera.photo_histogram);
    click(&mut menu, "compare", 240.);
    assert!(menu.settings.camera.photo_histogram);
    press(&mut menu, Key::Escape, 1);
    click(&mut menu, "pages", 275.);
    click(&mut menu, "open_grade", 210.);
    press(&mut menu, Key::Escape, 1);
    click(&mut menu, "pages", 380.);
    click(&mut menu, "open_tape", 210.);
    press(&mut menu, Key::Escape, 1);
    click(&mut menu, "pages", 60.);
    click(&mut menu, "open_quality", 210.);
    press(&mut menu, Key::Escape, 1);
    click(&mut menu, "apply", 200.);
    click(&mut menu, "compare", 200.);
    assert!(!menu.settings.camera.photo_histogram);
    press(&mut menu, Key::Up, 12);
    click(&mut menu, "undo", 220.);
    assert!(menu.settings.camera.photo_histogram);
}
