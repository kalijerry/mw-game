//! 新增控件、饮食营养、铭刻附魔、五大专题站点与车队蓝图的 `UiSound` 去重与零绘制发声测试。

use mw_items::PlayerInv;
use mw_ui::fleet_screen::FleetTab;
use mw_ui::notice::NoticeLevel;
use mw_ui::skin::Look;
use mw_ui::tokens::Breakpoint;
use mw_ui::widgets::{
    draw_button, draw_fluid_bar, draw_modal, draw_segmented, draw_toasts, draw_toggle,
    slider_with_ticks, ButtonOptions, FluidBarSpec, ModalSpec, ModalState, ModalTone,
    SegmentedState, ToastStack, ToggleState,
};
use mw_ui::{
    Button, Data, DrawList, Key, PadButton, Rect, Screen, Settings, Ui, UiAction, UiEvent, UiSound,
};

mod common;
mod ui_sound_fixtures;
use common::*;
use ui_sound_fixtures::{sample_diet, sample_enchant_view, sample_fleet_data, sample_sites};

fn setup(size: (f32, f32)) -> (World, PlayerInv, Ui) {
    (
        world(),
        PlayerInv::new(),
        Ui::new(size, Settings::default()),
    )
}

#[test]
fn new_widgets_emit_expected_sounds_and_draw_without_side_effects() {
    let mut toggle = ToggleState::new(false);
    toggle.focused = true;
    assert_eq!(
        toggle.handle_key(Key::Enter, true),
        Some(UiSound::Toggle(true))
    );
    assert_eq!(
        toggle.handle_pad(PadButton::South, true),
        Some(UiSound::Toggle(false))
    );
    toggle.enabled = false;
    assert_eq!(toggle.toggle(true), UiSound::Denied);

    let mut seg = SegmentedState::new(0);
    assert_eq!(seg.select(1, 3, true), Some(UiSound::Tab));
    assert_eq!(seg.select(1, 3, true), None, "重复选择同项不应发声");
    seg.enabled = false;
    assert_eq!(seg.select(2, 3, true), Some(UiSound::Denied));

    let mut modal = ModalState::default();
    modal.open(ModalTone::Accent, true);
    let mut toasts = ToastStack::new();
    toasts.push("已保存", NoticeLevel::Success);

    let mut out = DrawList::default();
    out.set_look(Look::Dark);
    draw_button(
        &mut out,
        Rect::new(0.0, 0.0, 96.0, 28.0),
        "确定",
        &ButtonOptions::default(),
    );
    draw_toggle(&mut out, Rect::new(0.0, 36.0, 36.0, 20.0), &toggle, true);
    draw_segmented(
        &mut out,
        Rect::new(0.0, 64.0, 160.0, 28.0),
        &["A", "B", "C"],
        &seg,
        true,
    );
    slider_with_ticks(
        &mut out,
        Rect::new(0.0, 100.0, 160.0, 24.0),
        0.5,
        "50%",
        5,
        false,
        false,
        true,
        Breakpoint::Standard,
    );
    draw_fluid_bar(
        &mut out,
        Rect::new(180.0, 0.0, 24.0, 100.0),
        &FluidBarSpec::default(),
    );
    draw_toasts(
        &mut out,
        Rect::new(220.0, 0.0, 240.0, 120.0),
        &toasts,
        true,
        Breakpoint::Standard,
    );
    draw_modal(
        &mut out,
        Rect::new(0.0, 0.0, 640.0, 480.0),
        &ModalSpec {
            title: "确认",
            body: "继续？",
            cancel_label: "取消",
            confirm_label: "确定",
            tone: ModalTone::Accent,
            breakpoint: Breakpoint::Standard,
        },
        &modal,
        true,
    );
    assert!(out.clips_balanced() && !out.cmds.is_empty());
}

#[test]
fn diet_panel_toggle_and_redraw_drain_cleanly_through_ui() {
    let (w, mut p, mut ui) = setup((1280.0, 720.0));
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.set_diet(Some(sample_diet()));
    ui.open_inventory(false);
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "绘制饮食入口不得发声");

    let toggle = match &ui.screen {
        Screen::Inventory(inv) => inv.diet_toggle_rect(&w.items, &p).expect("应有饮食按钮"),
        _ => unreachable!(),
    };
    goto(&mut ui, &d, &mut p, toggle);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(true)]);
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "绘制展开的饮食面板不得发声");

    let close_toggle = match &ui.screen {
        Screen::Inventory(inv) => inv
            .diet_toggle_rect(&w.items, &p)
            .expect("展开后应有饮食按钮"),
        _ => unreachable!(),
    };
    goto(&mut ui, &d, &mut p, close_toggle);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(ui.take_sounds(), vec![UiSound::Toggle(false)]);
    ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back], "关闭不得双响");
}

#[test]
fn enchant_screen_drains_and_deduplicates_sounds_through_ui() {
    let (w, mut p, mut ui) = setup((1280.0, 720.0));
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    ui.open_enchant(sample_enchant_view());
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "铭刻界面绘制不得发声");

    let tab1 = match &ui.screen {
        Screen::Enchant(s) => s.tab_rect(1).expect("应有重铸页签"),
        _ => unreachable!(),
    };
    goto(&mut ui, &d, &mut p, tab1);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab], "切页签仅响一次");

    ui.event(&UiEvent::Key(Key::NextPage), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    ui.event(&UiEvent::Key(Key::Right), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tick]);
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty());

    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![UiAction::Closed]);
    assert_eq!(ui.take_sounds(), vec![UiSound::Back], "Esc 关闭不得双响");
}

#[test]
fn five_specialized_sites_and_fleet_drain_and_deduplicate_through_ui() {
    let (w, mut p, mut ui) = setup((1024.0, 640.0));
    let d = Data {
        items: &w.items,
        recipes: &w.recipes,
    };
    for (name, buttons, view) in sample_sites() {
        ui.open_site(name.into(), vec!["row".into()], buttons);
        ui.set_site_view(view);
        for look in [Look::Dark, Look::Light] {
            let mut out = DrawList::default();
            out.set_look(look);
            ui.draw_screen(&d, &p, None, &mut out);
            assert!(ui.take_sounds().is_empty(), "{name} {look:?} 绘制不得发声");
        }
        let btn = match &ui.screen {
            Screen::Site(s) => s.button_rect(0),
            _ => unreachable!(),
        };
        goto(&mut ui, &d, &mut p, btn);
        press(&mut ui, &d, &mut p, Button::Left, false);
        assert_eq!(ui.take_sounds(), vec![UiSound::Click], "{name} 点击应单响");
        ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
        assert_eq!(ui.take_sounds(), vec![UiSound::Back], "{name} 关闭不得双响");
    }

    let (bps, docks, fleet) = sample_fleet_data();
    ui.open_fleet(bps, docks, fleet, false);
    ui.draw_screen(&d, &p, None, &mut DrawList::default());
    assert!(ui.take_sounds().is_empty(), "车队蓝图绘制不得发声");

    ui.event(&UiEvent::Key(Key::Tab), &d, &mut p, None);
    assert_eq!(ui.take_sounds(), vec![UiSound::Tab]);
    if let Screen::Fleet(s) = &mut ui.screen {
        s.set_tab(FleetTab::Fleet);
        assert!(s.take_sounds().is_empty());
    }
    let unpowered = Rect::new(
        (1024.0 + 660.0) * 0.5 - 96.0,
        (640.0 - 420.0) * 0.5 + 142.0,
        76.0,
        24.0,
    );
    goto(&mut ui, &d, &mut p, unpowered);
    press(&mut ui, &d, &mut p, Button::Left, false);
    assert_eq!(
        ui.take_sounds(),
        vec![UiSound::Denied],
        "生存跳转未通电停靠点应拒绝"
    );
    let acts = ui.event(&UiEvent::Key(Key::Escape), &d, &mut p, None);
    assert_eq!(acts, vec![UiAction::Closed]);
    assert_eq!(
        ui.take_sounds(),
        vec![UiSound::Back],
        "Fleet 兜底 Back 单响"
    );
}
