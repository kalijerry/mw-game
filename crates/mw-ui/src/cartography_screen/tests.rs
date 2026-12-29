//! 制图台界面交互与状态校验单元测试。

use super::{CartographyCmd, CartographyScreen, CartographyView};
use crate::action::UiAction;
use crate::draw::DrawList;
use crate::input::{Button, Key, UiEvent};
use crate::ui_audio::UiSound;

#[test]
fn buttons_and_shortcuts_respect_materials_and_lock_state() {
    let view = CartographyView {
        map_id: Some(7),
        scale: 1,
        locked: false,
        banner_count: 2,
        explored_pixels: 4096,
        has_paper: true,
        has_empty_map: true,
        has_glass_pane: false,
    };
    let mut screen = CartographyScreen::new((800.0, 600.0), view);
    assert_eq!(
        screen.event(&UiEvent::Char('1')),
        vec![UiAction::Cartography(CartographyCmd::ScaleUp)]
    );
    assert_eq!(screen.take_sounds(), vec![UiSound::Click]);

    assert_eq!(
        screen.event(&UiEvent::Char('2')),
        vec![UiAction::Cartography(CartographyCmd::Clone)]
    );
    assert_eq!(screen.take_sounds(), vec![UiSound::Click]);

    // 缺少玻璃板时拒绝锁定并播放 Denied。
    assert!(screen.event(&UiEvent::Char('3')).is_empty());
    assert_eq!(screen.take_sounds(), vec![UiSound::Denied]);

    // 已锁定地图只能复制，不能放大或再锁定。
    screen.set_view(CartographyView {
        map_id: Some(7),
        scale: 1,
        locked: true,
        banner_count: 2,
        explored_pixels: 4096,
        has_paper: true,
        has_empty_map: true,
        has_glass_pane: true,
    });
    assert!(screen.event(&UiEvent::Char('1')).is_empty());
    assert!(screen.event(&UiEvent::Char('3')).is_empty());
    let clone_btn = screen.op_buttons()[1];
    screen.event(&UiEvent::Move {
        x: clone_btn.x + 8.0,
        y: clone_btn.y + 8.0,
    });
    assert_eq!(
        screen.event(&UiEvent::Press {
            button: Button::Left,
            shift: false,
        }),
        vec![UiAction::Cartography(CartographyCmd::Clone)]
    );
    let mut list = DrawList::default();
    screen.draw(&mut list);
    assert!(!list.cmds.is_empty());

    assert_eq!(
        screen.event(&UiEvent::Key(Key::Escape)),
        vec![UiAction::Closed]
    );
}
