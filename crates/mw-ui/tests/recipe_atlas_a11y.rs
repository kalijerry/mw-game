//! 配方图鉴 S08 验收测试（下）：手柄三栏焦点循环、零修饰键全流程与窄屏互斥抽屉/触控命中区。

use mw_items::{GroupMode, PlayerInv};
use mw_ui::keybinds::accessibility::Accessibility;
use mw_ui::keybinds::gamepad::PadButton;
use mw_ui::keybinds::pad_adapter::{PadAdapter, PadState};
use mw_ui::layout_3col::RailMode;
use mw_ui::lookup_dock::DockMode;
use mw_ui::pad_nav::{route_pad_frame, FocusColumn, PadQuickAction, PadRoute, StickNav};
use mw_ui::{Button, Data, DrawCmd, DrawList, Key, Rect, Settings, Ui, UiAction, UiEvent};

mod common;
use common::*;

const WIDE: (f32, f32) = (1280.0, 720.0);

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

fn pad_press(
    adapter: &mut PadAdapter,
    stick: &mut StickNav,
    ui: &mut Ui,
    d: &Data,
    p: &mut PlayerInv,
    btn: PadButton,
    hold_lt: bool,
) -> Vec<UiAction> {
    let mut raw = PadState {
        connected: true,
        left_trigger: if hold_lt { 1.0 } else { 0.0 },
        ..PadState::default()
    };
    raw.set_button(btn, true);
    let frame = adapter.update(&raw, &Accessibility::default(), 0.016);
    let PadRoute::Ui(evs) = route_pad_frame(&frame, stick, 0.016, false, true) else {
        panic!("界面打开时手柄输入必须转给界面");
    };
    let mut actions = Vec::new();
    for ev in evs {
        actions.extend(ui.event(&ev, d, p, None));
    }
    let rel = PadState {
        connected: true,
        ..PadState::default()
    };
    let f2 = adapter.update(&rel, &Accessibility::default(), 0.016);
    let _ = route_pad_frame(&f2, stick, 0.016, false, true);
    actions
}

#[test]
fn gamepad_three_col_nav_modifier_free_workflow_and_narrow_phone_drawers() {
    let w = world();
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    let (mut ui, mut p) = (Ui::new(WIDE, Settings::default()), PlayerInv::new());
    ui.enable_recipes();
    p.inv.set(0, Some(stack(&w, "iron_ingot", 16)));
    p.inv.set(1, Some(stack(&w, "gear", 1)));
    ui.open_inventory(true);

    // 1. 手柄 LB/RB 三栏跃迁（Center ↔ RightDock ↔ LeftRail）。
    let (mut adapter, mut stick) = (PadAdapter::new(), StickNav::default());
    assert_eq!(ui.focus_column(), FocusColumn::Center);
    pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::RightBumper,
        false,
    );
    assert_eq!(ui.focus_column(), FocusColumn::RightDock);
    pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::LeftBumper,
        false,
    );
    assert_eq!(ui.focus_column(), FocusColumn::Center);
    pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::LeftBumper,
        false,
    );
    assert_eq!(ui.focus_column(), FocusColumn::LeftRail);
    pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::RightBumper,
        false,
    );
    assert_eq!(ui.focus_column(), FocusColumn::Center);

    // 2. 零修饰键手柄全流程：Y 收藏 -> Select 操作菜单完成收藏工艺链 / BOM / 填最大份 / 连锁合成 / 钉选 HUD。
    let gear_slot = slot_rect(&ui, mw_ui::slots::Region::Player, 1);
    goto(&mut ui, &d, &mut p, gear_slot);
    let act = pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::North,
        false,
    );
    assert_eq!(act, vec![UiAction::BookmarksChanged]);
    assert!(ui
        .bookmarks()
        .legacy_item_keys()
        .iter()
        .any(|k| k == "gear"));

    let mut saw_fill_max = false;
    let mut saw_chain_fill = false;
    for target in [
        PadQuickAction::SaveChain,
        PadQuickAction::OpenBom,
        PadQuickAction::FillMax,
        PadQuickAction::ChainCraft,
        PadQuickAction::PinHud,
    ] {
        if ui.flow_open() {
            pad_press(
                &mut adapter,
                &mut stick,
                &mut ui,
                &d,
                &mut p,
                PadButton::West,
                false,
            );
            pad_press(
                &mut adapter,
                &mut stick,
                &mut ui,
                &d,
                &mut p,
                PadButton::East,
                false,
            );
        }
        goto(&mut ui, &d, &mut p, gear_slot);
        pad_press(
            &mut adapter,
            &mut stick,
            &mut ui,
            &d,
            &mut p,
            PadButton::Select,
            false,
        );
        let menu = ui.pad_action_menu().expect("Select 应弹出无修饰键动作菜单");
        let idx = menu
            .items
            .iter()
            .position(|&a| a == target)
            .unwrap_or_else(|| panic!("菜单应包含 {target:?}"));
        for _ in 0..idx {
            pad_press(
                &mut adapter,
                &mut stick,
                &mut ui,
                &d,
                &mut p,
                PadButton::DpadDown,
                false,
            );
        }
        let got = pad_press(
            &mut adapter,
            &mut stick,
            &mut ui,
            &d,
            &mut p,
            PadButton::South,
            false,
        );
        if target == PadQuickAction::FillMax {
            saw_fill_max = got.iter().any(|a| {
                matches!(
                    a,
                    UiAction::FillRecipe {
                        mode: mw_items::fill_plan::FillMode::MaxBatch,
                        ..
                    }
                )
            });
        }
        if target == PadQuickAction::ChainCraft {
            saw_chain_fill = got.iter().any(|a| matches!(a, UiAction::FillRecipe { .. }));
        }
    }
    assert!(ui
        .bookmarks()
        .groups
        .iter()
        .any(|g| g.mode == GroupMode::ChainMode && g.pinned_hud));
    assert!(saw_fill_max, "无修饰键菜单应能触发批量最大填料 FillRecipe");
    assert!(saw_chain_fill, "无修饰键菜单应能触发工艺链拓扑填料动作");

    // 3. LT+X 查用途与纯鼠标单击（零 Shift/Ctrl/Alt）打开导出弹窗。
    goto(&mut ui, &d, &mut p, gear_slot);
    pad_press(
        &mut adapter,
        &mut stick,
        &mut ui,
        &d,
        &mut p,
        PadButton::West,
        true,
    );
    assert!(ui.dock_mut().window.is_open());
    ui.dock_mut().window.close();
    ui.dock_mut()
        .show(w.items.id("gear").unwrap(), DockMode::HowToMake);
    assert!(ui.dock_mut().window.is_open());
    ui.dock_mut().window.close();

    let rail_r = ui.rail_rect().unwrap();
    let (ex, ey) = find_text(&ui, &d, &p, "⤴", rail_r);
    ui.event(&UiEvent::Move { x: ex, y: ey + 4.0 }, &d, &mut p, None);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert!(ui.preset_dialog_open());
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);

    // 4. 窄屏手机比例 + 触控模式：左收藏栏与右目录互斥抽屉展开，命中区 ≥ 44×44。
    let mut phone = Ui::new((540.0, 900.0), Settings::default());
    phone.enable_recipes();
    phone.set_touch(true);
    phone.open_inventory(false);
    let lay0 = phone.layout_3col().unwrap();
    let RailMode::Collapsed(left_t) = lay0.rail else {
        panic!("手机窄屏左栏应折叠");
    };
    let right_t = lay0.dock_toggle.expect("手机窄屏右目录应折叠为抽屉开关");
    assert!(left_t.w >= 44.0 && left_t.h >= 44.0 && right_t.w >= 44.0 && right_t.h >= 44.0);

    goto(&mut phone, &d, &mut p, left_t);
    press(&mut phone, &d, &mut p, Button::Left, false);
    assert!(phone.rail_mut().drawer_open() && !phone.dock_mut().drawer_open());

    goto(&mut phone, &d, &mut p, right_t);
    press(&mut phone, &d, &mut p, Button::Left, false);
    assert!(phone.dock_mut().drawer_open() && !phone.rail_mut().drawer_open());
    assert!(phone.layout_3col().unwrap().dock_drawer);
}
