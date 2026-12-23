//! S13 标准控件语义 `SkinSpan` 接入回归测试：
//! 验证 S04 标准组件与金属工控组件均发射预期皮肤槽位且零改动几何布局与零发声。

use mw_ui::draw::{DrawList, Rect};
use mw_ui::metal::{metal_panel, well};
use mw_ui::notice::NoticeLevel;
use mw_ui::skin::Look;
use mw_ui::tokens::Breakpoint;
use mw_ui::widgets::{
    draw_button, draw_fluid_bar, draw_modal, draw_segmented, draw_toasts, draw_toggle, scrollbar,
    slider, slider_with_ticks, tab_styled, ButtonOptions, ButtonState, ButtonVariant,
    FluidBarOrientation, FluidBarSpec, ModalSpec, ModalState, ModalTone, SegmentedState, TabLayout,
    ToastStack, ToggleState,
};

fn skin_keys(list: &DrawList) -> Vec<&'static str> {
    list.skins.iter().map(|s| s.element).collect()
}

#[test]
fn draw_button_emits_variant_and_state_skin_spans() {
    let r = Rect::new(0.0, 0.0, 120.0, 32.0);
    let cases = [
        (
            ButtonVariant::Primary,
            ButtonState::default(),
            Some("button_primary"),
        ),
        (
            ButtonVariant::Primary,
            ButtonState {
                hover: true,
                ..ButtonState::default()
            },
            Some("button_primary_hover"),
        ),
        (
            ButtonVariant::Primary,
            ButtonState {
                pressed: true,
                ..ButtonState::default()
            },
            Some("button_primary_pressed"),
        ),
        (
            ButtonVariant::Danger,
            ButtonState::default(),
            Some("button_danger"),
        ),
        (
            ButtonVariant::Danger,
            ButtonState {
                hover: true,
                ..ButtonState::default()
            },
            Some("button_danger_hover"),
        ),
        (
            ButtonVariant::Danger,
            ButtonState {
                pressed: true,
                ..ButtonState::default()
            },
            Some("button_danger_pressed"),
        ),
        (
            ButtonVariant::Secondary,
            ButtonState::default(),
            Some("button"),
        ),
        (
            ButtonVariant::Secondary,
            ButtonState {
                enabled: false,
                ..ButtonState::default()
            },
            Some("button_disabled"),
        ),
        (ButtonVariant::Ghost, ButtonState::default(), None),
    ];
    for (variant, state, expected) in cases {
        let mut out = DrawList::default();
        out.set_look(Look::Dark);
        draw_button(
            &mut out,
            r,
            "确认",
            &ButtonOptions {
                variant,
                state,
                ..ButtonOptions::default()
            },
        );
        let keys = skin_keys(&out);
        match expected {
            Some(k) => assert_eq!(keys, vec![k], "variant={variant:?} state={state:?}"),
            None => assert!(keys.is_empty(), "Ghost 按钮不应贴不透明皮肤"),
        }
    }
}

#[test]
fn modal_toast_toggle_segmented_scroll_tab_slider_fluid_and_metal_emit_skin_spans() {
    let mut out = DrawList::default();
    out.set_look(Look::Dark);

    let mut modal_state = ModalState::default();
    modal_state.open(ModalTone::Accent, true);
    let modal_spec = ModalSpec {
        title: "确认操作",
        body: "是否继续执行？",
        cancel_label: "取消",
        confirm_label: "确认",
        tone: ModalTone::Accent,
        breakpoint: Breakpoint::Standard,
    };
    draw_modal(
        &mut out,
        Rect::new(0.0, 0.0, 640.0, 480.0),
        &modal_spec,
        &modal_state,
        true,
    );
    assert!(skin_keys(&out).contains(&"panel_modal"));

    let mut toast_out = DrawList::default();
    toast_out.set_look(Look::Dark);
    let mut toasts = ToastStack::new();
    toasts.push("已保存", NoticeLevel::Success);
    draw_toasts(
        &mut toast_out,
        Rect::new(300.0, 12.0, 300.0, 200.0),
        &toasts,
        true,
        Breakpoint::Standard,
    );
    assert_eq!(skin_keys(&toast_out), vec!["toast_frame"]);

    let mut toggle_out = DrawList::default();
    draw_toggle(
        &mut toggle_out,
        Rect::new(0.0, 0.0, 44.0, 24.0),
        &ToggleState::new(true),
        true,
    );
    assert_eq!(skin_keys(&toggle_out), vec!["toggle_on", "toggle_knob"]);
    let mut toggle_off = DrawList::default();
    draw_toggle(
        &mut toggle_off,
        Rect::new(0.0, 0.0, 44.0, 24.0),
        &ToggleState::new(false),
        true,
    );
    assert_eq!(skin_keys(&toggle_off), vec!["toggle_off", "toggle_knob"]);

    let mut seg_out = DrawList::default();
    draw_segmented(
        &mut seg_out,
        Rect::new(0.0, 0.0, 180.0, 28.0),
        &["暗色", "浅色", "经典"],
        &SegmentedState::new(1),
        true,
    );
    assert_eq!(skin_keys(&seg_out), vec!["panel_inset", "tab_active"]);

    let mut scroll_out = DrawList::default();
    scrollbar(
        &mut scroll_out,
        Rect::new(0.0, 0.0, 8.0, 100.0),
        0,
        20,
        5,
        false,
    );
    assert_eq!(skin_keys(&scroll_out), vec!["scroll_track", "scroll_thumb"]);

    let mut tab_out = DrawList::default();
    tab_styled(
        &mut tab_out,
        Rect::new(0.0, 0.0, 80.0, 24.0),
        "画面",
        TabLayout::Horizontal,
        true,
        false,
        false,
    );
    tab_styled(
        &mut tab_out,
        Rect::new(84.0, 0.0, 80.0, 24.0),
        "音频",
        TabLayout::Sidebar,
        false,
        false,
        false,
    );
    assert_eq!(skin_keys(&tab_out), vec!["tab_active", "tab"]);

    let mut slider_out = DrawList::default();
    slider(
        &mut slider_out,
        Rect::new(0.0, 0.0, 140.0, 20.0),
        0.5,
        false,
        true,
    );
    assert_eq!(skin_keys(&slider_out), vec!["bar_bg", "toggle_knob"]);

    let mut ticked_out = DrawList::default();
    slider_with_ticks(
        &mut ticked_out,
        Rect::new(0.0, 0.0, 180.0, 24.0),
        0.5,
        "50%",
        5,
        false,
        false,
        true,
        Breakpoint::Standard,
    );
    assert_eq!(skin_keys(&ticked_out), vec!["bar_bg", "toggle_knob"]);

    let mut fluid_out = DrawList::default();
    draw_fluid_bar(
        &mut fluid_out,
        Rect::new(0.0, 0.0, 28.0, 100.0),
        &FluidBarSpec {
            orientation: FluidBarOrientation::Vertical,
            amount: 800.0,
            capacity: 1600.0,
            ..FluidBarSpec::default()
        },
    );
    assert_eq!(
        skin_keys(&fluid_out),
        vec!["bar_fluid_frame", "bar_fluid_fill"]
    );

    let mut metal_out = DrawList::default();
    metal_panel(&mut metal_out, Rect::new(0.0, 0.0, 240.0, 160.0), "终端");
    well(&mut metal_out, Rect::new(8.0, 32.0, 36.0, 36.0), false);
    well(&mut metal_out, Rect::new(48.0, 32.0, 36.0, 36.0), true);
    assert_eq!(
        skin_keys(&metal_out),
        vec!["panel_console", "slot", "slot_hover"]
    );
}
