//! 左侧收藏栏分组管理测试：重排（拖拽/Alt+↑↓/跨组）、滚轮与加减按钮缩放、折叠/模式切换、
//! 删除撤销条（按 dt 推进）及多种外观下的裁切与音效回归。

use mw_items::{BookmarkEntry, GroupMode, ItemId, PlayerInv};
use mw_ui::bookmark_rail::UNDO_DURATION_SECS;
use mw_ui::settings::{UiBrightness, UiStyle};
use mw_ui::{
    Button, Data, DrawCmd, DrawList, Key, Modifiers, Rect, Settings, Ui, UiAction, UiEvent, UiSound,
};

mod common;
use common::*;

const WIDE: (f32, f32) = (1280.0, 720.0);

fn find_item(ui: &Ui, d: &Data, p: &PlayerInv, id: ItemId, bounds: Rect) -> Rect {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Item { rect, item, .. }
                if *item == id && bounds.contains(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5) =>
            {
                Some(*rect)
            }
            _ => None,
        })
        .expect("左栏应能找到目标物品图标")
}

fn find_text(ui: &Ui, d: &Data, p: &PlayerInv, text: &str, bounds: Rect) -> (f32, f32) {
    let mut list = DrawList::default();
    ui.draw_screen(d, p, None, &mut list);
    list.cmds
        .iter()
        .find_map(|c| match c {
            DrawCmd::Text { x, y, text: t, .. } if t == text && bounds.contains(*x, *y) => {
                Some((*x, *y))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("未找到文字 {text:?}"))
}

#[test]
fn reorder_by_alt_arrows_and_drag_and_scale_by_wheel_and_buttons() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(false);
    let iron = w.items.id("iron_ingot").unwrap();
    let coal = w.items.id("coal").unwrap();
    ui.update_bookmarks(|b| {
        b.toggle_item(None, "iron_ingot");
        b.toggle_item(None, "coal");
        true
    });

    let rail_r = ui.rail_rect().unwrap();
    // 1. Alt+Down 键盘重排。
    let iron_r = find_item(&ui, &d, &p, iron, rail_r);
    goto(&mut ui, &d, &mut p, iron_r);
    let alt = Modifiers {
        alt: true,
        ..Modifiers::NONE
    };
    assert_eq!(
        ui.event(
            &UiEvent::KeyMod {
                key: Key::Down,
                mods: alt
            },
            &d,
            &mut p,
            None
        ),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Tick]);
    assert_eq!(ui.bookmarks().groups[0].entries[0].item_key(), "coal");
    assert_eq!(ui.bookmarks().groups[0].entries[1].item_key(), "iron_ingot");

    // 2. 拖拽重排：将底部的 iron_ingot 拖回顶部 coal 处。
    let iron_r = find_item(&ui, &d, &p, iron, rail_r);
    let coal_r = find_item(&ui, &d, &p, coal, rail_r);
    goto(&mut ui, &d, &mut p, iron_r);
    press(&mut ui, &d, &mut p, Button::Left, false);
    goto(&mut ui, &d, &mut p, coal_r);
    release(&mut ui, &d, &mut p, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert_eq!(ui.bookmarks().groups[0].entries[0].item_key(), "iron_ingot");

    // 3. 滚轮（±1、Shift ±8、Ctrl ×10）与显式 [-]/[+] 缩放数量。
    let iron_r = find_item(&ui, &d, &p, iron, rail_r);
    goto(&mut ui, &d, &mut p, iron_r);
    ui.event(&UiEvent::Scroll(-1), &d, &mut p, None);
    let shift = Modifiers::shift_only(true);
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::NONE
    };
    ui.event(
        &UiEvent::ScrollMod {
            delta: -1,
            mods: shift,
        },
        &d,
        &mut p,
        None,
    );
    ui.event(
        &UiEvent::ScrollMod {
            delta: -1,
            mods: ctrl,
        },
        &d,
        &mut p,
        None,
    );
    assert!(matches!(
        ui.bookmarks().groups[0].entries[0],
        BookmarkEntry::PinnedItem {
            target_count: 100,
            ..
        }
    ));

    let dec_r = Rect::new(rail_r.right() - 60.0, iron_r.y, 14.0, iron_r.h);
    let inc_r = Rect::new(rail_r.right() - 20.0, iron_r.y, 14.0, iron_r.h);
    goto(&mut ui, &d, &mut p, inc_r);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(matches!(
        ui.bookmarks().groups[0].entries[0],
        BookmarkEntry::PinnedItem {
            target_count: 101,
            ..
        }
    ));
    goto(&mut ui, &d, &mut p, dec_r);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(matches!(
        ui.bookmarks().groups[0].entries[0],
        BookmarkEntry::PinnedItem {
            target_count: 100,
            ..
        }
    ));
}

#[test]
fn group_create_collapse_mode_cross_drag_and_undo_toast_lifecycle() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    ui.open_inventory(false);
    let iron = w.items.id("iron_ingot").unwrap();
    ui.update_bookmarks(|b| {
        b.toggle_item(None, "iron_ingot");
        true
    });
    let rail_r = ui.rail_rect().unwrap();

    // 1. 点击栏头 [+] 新建空分组。
    let (nx, ny) = find_text(
        &ui,
        &d,
        &p,
        "+",
        Rect::new(rail_r.x, rail_r.y, rail_r.w, 32.0),
    );
    ui.event(&UiEvent::Move { x: nx, y: ny + 4.0 }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert_eq!(ui.bookmarks().groups.len(), 2);

    // 2. 点击组头模式按钮切换 ListMode -> ChainMode，并测试折叠/展开。
    let (mx, my) = find_text(&ui, &d, &p, "≡", rail_r);
    ui.event(&UiEvent::Move { x: mx, y: my + 4.0 }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    assert_eq!(ui.bookmarks().groups[0].mode, GroupMode::ChainMode);

    let fold_pt = (rail_r.x + 24.0, my + 4.0);
    ui.event(
        &UiEvent::Move {
            x: fold_pt.0,
            y: fold_pt.1,
        },
        &d,
        &mut p,
        None,
    );
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(false)]);
    assert!(ui.bookmarks().groups[0].collapsed);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    assert!(!ui.bookmarks().groups[0].collapsed);

    // 3. 跨组拖拽：把 group[0] 的 iron_ingot 拖到 group[1] 组头上。
    let iron_r = find_item(&ui, &d, &p, iron, rail_r);
    let g1_y = iron_r.bottom() + 14.0;
    goto(&mut ui, &d, &mut p, iron_r);
    press(&mut ui, &d, &mut p, Button::Left, false);
    ui.event(
        &UiEvent::Move {
            x: rail_r.x + 24.0,
            y: g1_y,
        },
        &d,
        &mut p,
        None,
    );
    release(&mut ui, &d, &mut p, Button::Left);
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert!(ui.bookmarks().groups[0].entries.is_empty());
    assert_eq!(ui.bookmarks().groups[1].entries.len(), 1);

    // 4. 删除第一组 -> 撤销条按帧 dt 推进 -> 窗口内点击「撤销」完整恢复位置与内容。
    let (dx, dy) = find_text(&ui, &d, &p, "×", rail_r);
    ui.event(&UiEvent::Move { x: dx, y: dy + 4.0 }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Back]);
    assert_eq!(ui.bookmarks().groups.len(), 1);
    assert!(ui.rail_mut().pending_undo().is_some());

    for _ in 0..20 {
        ui.event(&UiEvent::Tick { dt: 0.1 }, &d, &mut p, None);
    }
    let (ux, uy) = find_text(&ui, &d, &p, "撤销", rail_r);
    ui.event(&UiEvent::Move { x: ux, y: uy + 4.0 }, &d, &mut p, None);
    assert_eq!(
        press(&mut ui, &d, &mut p, Button::Left, false),
        vec![UiAction::BookmarksChanged]
    );
    assert_eq!(ui.take_sounds(), vec![UiSound::Click]);
    assert_eq!(ui.bookmarks().groups.len(), 2);
    assert_eq!(ui.bookmarks().groups[0].mode, GroupMode::ChainMode);

    // 5. 再次删除并推进超过 UNDO_DURATION_SECS 后自动消失，不依赖墙钟。
    ui.event(&UiEvent::Move { x: dx, y: dy + 4.0 }, &d, &mut p, None);
    press(&mut ui, &d, &mut p, Button::Left, false);
    for _ in 0..((UNDO_DURATION_SECS / 0.1) as usize + 2) {
        ui.event(&UiEvent::Tick { dt: 0.1 }, &d, &mut p, None);
    }
    assert!(ui.rail_mut().pending_undo().is_none());

    // 6. 所有主题外观下绘制均无报错且裁切栈成对闭合。
    for (style, bright) in [
        (UiStyle::Classic, UiBrightness::Dark),
        (UiStyle::Modern, UiBrightness::Light),
        (UiStyle::Modern, UiBrightness::Dark),
    ] {
        ui.settings.appearance.style = style;
        ui.settings.appearance.brightness = bright;
        let mut out = DrawList::default();
        ui.draw_screen(&d, &p, None, &mut out);
        assert!(out.clips_balanced());
    }
}
