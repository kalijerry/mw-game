//! 无窗口操作：从暂停菜单进画面设置，打开光影包页，再退回来。

use mw_ui::i18n::tr;
use mw_ui::menu::{Menu, Page};
use mw_ui::{Button, DrawCmd, DrawList, Key, Settings, UiEvent};

fn find(menu: &Menu, label: &str) -> Option<(f32, f32)> {
    let mut list = DrawList::default();
    menu.draw(&mut list);
    list.cmds.iter().find_map(|c| match c {
        DrawCmd::Text { x, y, text, .. } if text == label => Some((*x, *y + 2.)),
        _ => None,
    })
}

fn click(menu: &mut Menu, key: &str) {
    let label = tr(key);
    for _ in 0..60 {
        if let Some((x, y)) = find(menu, &label) {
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
        menu.event(&UiEvent::Scroll(1));
    }
    panic!("找不到 {label}");
}

#[test]
fn the_picture_tab_opens_the_pack_page_and_escape_returns() {
    for size in [(750., 474.), (1280., 720.)] {
        let mut menu = Menu::new(size, Settings::default());
        menu.page = Page::Settings;
        click(&mut menu, "settings.tab.lighting");
        click(&mut menu, "shaderpack.open");
        assert_eq!(menu.page, Page::ShaderPacks);
        assert!(find(&menu, &tr("shaderpack.title")).is_some());
        menu.event(&UiEvent::Key(Key::Escape));
        assert_eq!(menu.page, Page::Settings);
        click(&mut menu, "shaderpack.open");
        click(&mut menu, "shaderpack.button.done");
        assert_eq!(menu.page, Page::Settings);
    }
}
