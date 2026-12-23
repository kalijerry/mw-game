//! 暂停菜单触屏模式与桌面零回归布局测试。

use super::*;
use crate::draw::{DrawCmd, DrawList};
use crate::scale::effective_scale;
use crate::settings::Settings;
use crate::theme::PAD;
use crate::tokens::TOUCH_TARGET_MIN;
use crate::ui::{Screen, Ui};
use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};

const PHONE_WINDOWS: [(f32, f32); 6] = [
    (568.0, 320.0),
    (640.0, 340.0),
    (800.0, 360.0),
    (844.0, 390.0),
    (854.0, 480.0),
    (915.0, 412.0),
];

fn has_hint(list: &DrawList, hint: &str) -> bool {
    list.cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == hint))
}

fn with_lab(mut menu: Menu) -> Menu {
    menu.lab = vec![LabRow {
        title: "实验甲".into(),
        summary: String::new(),
        on: false,
        problem: None,
    }];
    menu
}

fn assert_rows_fit(menu: &Menu, size: (f32, f32), rows: usize, what: &str) {
    let col = menu.column(rows);
    assert!(
        col.x >= -0.5
            && col.y >= -0.5
            && col.right() <= size.0 + 0.5
            && col.bottom() <= size.1 + 0.5,
        "{what}: 面板 {col:?} 超出 {size:?}"
    );
    let mut prev_bottom: Option<f32> = None;
    for i in 0..rows {
        let r = menu.row(rows, i);
        assert!(
            r.x >= col.x - 0.5
                && r.y >= col.y - 0.5
                && r.right() <= col.right() + 0.5
                && r.bottom() <= col.bottom() + 0.5,
            "{what}: 按钮 {i} {r:?} 超出面板 {col:?}"
        );
        if let Some(pb) = prev_bottom {
            assert!(r.y >= pb + GAP - 0.5, "{what}: 按钮 {i} 与上一行重叠");
        }
        prev_bottom = Some(r.bottom());
    }
}

#[test]
fn desktop_menu_layout_and_hint_are_unchanged() {
    let menu = Menu::new((1280.0, 720.0), Settings::default());
    let rows = menu.main_items().len();
    assert_eq!(menu.row_height(rows), ROW);
    let col = menu.column(rows);
    assert_eq!(col.w, WIDTH);
    assert_eq!(col.h, rows as f32 * (ROW + GAP) + 44.0);
    for i in 0..rows {
        let r = menu.row(rows, i);
        assert_eq!(r.h, ROW);
        assert_eq!(r.w, WIDTH - 2.0 * PAD);
    }
    let mut out = DrawList::default();
    menu.draw(&mut out);
    let hint = crate::keybinds::function_hint(&Settings::default().keys);
    assert!(has_hint(&out, &hint), "桌面宽屏应保留键盘功能键提示");
}

#[test]
fn touch_menu_hides_keyboard_hint_and_enlarges_buttons_on_phones() {
    let hint = crate::keybinds::function_hint(&Settings::default().keys);
    for window in PHONE_WINDOWS {
        let scale = effective_scale(0.0, window);
        let size = (window.0 / scale, window.1 / scale);
        for extra_lab in [false, true] {
            let mut menu = Menu::new(size, Settings::default());
            if extra_lab {
                menu = with_lab(menu);
            }
            menu.set_touch(true);
            menu.set_scale(scale);
            let rows = menu.main_items().len();
            let what = format!("window={window:?} scale={scale:.3} lab={extra_lab}");
            assert_rows_fit(&menu, size, rows, &what);

            let rendered_h = menu.row_height(rows) * scale;
            let fits_full = !(extra_lab && window.1 <= 320.0);
            if fits_full {
                assert!(
                    rendered_h >= TOUCH_TARGET_MIN - 0.1,
                    "{what}: 按钮屏幕高度 {rendered_h:.2} 小于触控最小值 {TOUCH_TARGET_MIN}"
                );
            }

            let mut out = DrawList::default();
            menu.draw(&mut out);
            assert!(!has_hint(&out, &hint), "{what}: 触屏暂停页不得显示键盘提示");

            // 命中区域须与放大后的按钮底边一致。
            let last = menu.row(rows, rows - 1);
            menu.pointer = (last.x + last.w / 2.0, last.bottom() - 1.0);
            assert_eq!(menu.hit_row(rows), Some(rows - 1), "{what}");
        }
    }
}

#[test]
fn touch_menu_fits_ultra_tiny_viewport_without_overlap() {
    let size = (420.0, 260.0);
    let mut menu = with_lab(Menu::new(size, Settings::default()));
    menu.set_touch(true);
    menu.set_scale(1.0);
    let rows = menu.main_items().len();
    assert_rows_fit(&menu, size, rows, "ultra tiny");
    let mut out = DrawList::default();
    menu.draw(&mut out);
    let hint = crate::keybinds::function_hint(&Settings::default().keys);
    assert!(!has_hint(&out, &hint));
}

#[test]
fn ui_forwards_touch_and_scale_to_live_and_future_menus() {
    let items = ItemRegistry::from_json(r#"{"items":[]}"#).unwrap();
    let recipes = RecipeRegistry::default();
    let data = crate::ui::Data {
        items: &items,
        recipes: &recipes,
    };
    let mut player = PlayerInv::new();
    let mut ui = Ui::new((854.0, 480.0), Settings::default());
    ui.set_touch(true);
    ui.set_scale(1.0);
    ui.event(&UiEvent::Key(Key::Escape), &data, &mut player, None);
    let Screen::Menu(menu) = &ui.screen else {
        panic!("暂停菜单未打开");
    };
    assert!(menu.touch && menu.row_height(menu.main_items().len()) >= TOUCH_TARGET_MIN);

    let mut out = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut out);
    let hint = crate::keybinds::function_hint(&Settings::default().keys);
    assert!(!has_hint(&out, &hint));

    ui.set_touch(false);
    let mut out_desktop = DrawList::default();
    ui.draw_screen(&data, &player, None, &mut out_desktop);
    assert!(has_hint(&out_desktop, &hint));
}
