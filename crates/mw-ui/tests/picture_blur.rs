//! 在窄屏实际菜单内操作光圈和色边，核对防晕与存盘。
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
            // 底部尚未完整露出的行会被页脚挡住，滚到滑条也能点到时再按下。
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
fn bokeh_controls_follow_the_lens_without_changing_quality() {
    let mut menu = Menu::new((480., 720.), Settings::default());
    menu.page = Page::Settings;
    let before = menu.settings.shaders;
    press(&mut menu, Key::Tab, 1);
    click(&mut menu, "open_cinema", 200.);
    press(&mut menu, Key::Down, 1);
    press(&mut menu, Key::Right, 1);
    click(&mut menu, "open_optics", 340.);
    press(&mut menu, Key::Down, 4);
    press(&mut menu, Key::Right, 1);
    assert!(menu.settings.optics.enabled);
    press(&mut menu, Key::Down, 13);
    press(&mut menu, Key::Right, 1);
    assert!((menu.settings.optics.roundness - 0.30).abs() < 1e-5);
    press(&mut menu, Key::Down, 2);
    click(&mut menu, "blur_rim", 340.);
    click(&mut menu, "blur_axial", 300.);
    let s = &mut menu.settings;
    assert!(s.optics.rim > 0. && s.optics.axial > 0.);
    assert_eq!(s.shaders, before);
    let original = s.optics.clone();
    s.accessibility.comfort = true;
    assert!(!s.shown_optics().enabled);
    s.accessibility.comfort = false;
    assert_eq!(
        Settings::from_json(&s.to_json()).unwrap().shown_optics(),
        original
    );
}
