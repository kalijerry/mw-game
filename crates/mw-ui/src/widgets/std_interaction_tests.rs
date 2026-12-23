//! 标准控件库交互音效、触控热区、减弱动态效果与多条语义 Toast 单元测试。

use std::time::{Duration, Instant};

use mw_items::ItemId;

use super::std_tests::sample_items;
use super::*;
use crate::draw::{DrawCmd, DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::PadButton;
use crate::notice::{NoticeLevel, NoticeQueue};
use crate::skin::Look;
use crate::tokens::{Breakpoint, SLOT_MIN, TOUCH_TARGET_MIN};
use crate::ui_audio::UiSound;

fn list(look: Look) -> DrawList {
    DrawList {
        look,
        ..Default::default()
    }
}

#[test]
fn interactions_sounds_and_compact_hitboxes_follow_contract() {
    assert_eq!(button_activate(true), (true, UiSound::Click));
    assert_eq!(button_activate(false), (false, UiSound::Denied));
    let compact_btn = button_hit_rect(Rect::new(10.0, 10.0, 24.0, 24.0), Breakpoint::Compact);
    assert!(compact_btn.w >= TOUCH_TARGET_MIN && compact_btn.h >= TOUCH_TARGET_MIN);

    let mut toggle = ToggleState::new(false);
    toggle.focused = true;
    assert_eq!(
        toggle.handle_key(Key::Enter, false),
        Some(UiSound::Toggle(true))
    );
    assert_eq!(
        toggle.handle_pad(PadButton::South, true),
        Some(UiSound::Toggle(false))
    );
    toggle.enabled = false;
    assert_eq!(toggle.toggle(true), UiSound::Denied);
    assert!(
        toggle_hit_rect(Rect::new(0.0, 0.0, 36.0, 20.0), Breakpoint::Compact).h >= TOUCH_TARGET_MIN
    );

    let mut seg = SegmentedState::new(0);
    seg.focused = true;
    let r = Rect::new(0.0, 0.0, 150.0, 28.0);
    let click = UiEvent::Press {
        button: Button::Left,
        shift: false,
    };
    assert_eq!(
        seg.handle_event(r, 3, (125.0, 14.0), &click, Breakpoint::Standard, false),
        Some(UiSound::Tab)
    );
    assert_eq!(seg.selected, 2);
    assert_eq!(
        seg.handle_pad(PadButton::DpadLeft, 3, true),
        Some(UiSound::Tab)
    );
    assert_eq!(seg.selected, 1);

    // 危险模态默认焦点在取消按钮，Esc 与 East 返回 Back。
    let mut modal = ModalState::default();
    modal.open(ModalTone::Danger, true);
    assert_eq!(modal.focus, ModalFocus::Cancel);
    let spec = ModalSpec {
        title: "删档",
        body: "不可恢复",
        cancel_label: "取消",
        confirm_label: "删除",
        tone: ModalTone::Danger,
        breakpoint: Breakpoint::Compact,
    };
    let (_, c_r, ok_r) = modal_layout(Rect::new(0.0, 0.0, 480.0, 320.0), Breakpoint::Compact);
    assert!(c_r.h >= TOUCH_TARGET_MIN && ok_r.h >= TOUCH_TARGET_MIN);
    assert_eq!(
        modal.handle_pad(PadButton::DpadRight),
        (ModalOutcome::Pending, Some(UiSound::Tick))
    );
    assert_eq!(
        modal.handle_event(
            Rect::new(0.0, 0.0, 480.0, 320.0),
            &spec,
            (0.0, 0.0),
            &UiEvent::Key(Key::Escape)
        ),
        (ModalOutcome::Cancelled, Some(UiSound::Back))
    );

    // 物品选择器模糊搜索与导航。
    let items = sample_items();
    assert!(fuzzy_match("copper_coil", "cc"));
    assert!(!fuzzy_match("iron_ingot", "xyz"));
    let mut picker = ItemPickerState {
        categories: vec!["全部".into(), "电子".into()],
        ..ItemPickerState::default()
    };
    let (_, s1) = picker.handle_key(Key::Right, &items, 2);
    assert_eq!(s1, Some(UiSound::Tick));
    let (picked, s2) = picker.handle_key(Key::Enter, &items, 2);
    assert_eq!((picked, s2), (Some(ItemId(2)), Some(UiSound::Click)));
    let (_, s3) = picker.handle_pad(PadButton::RightBumper, &items, 2);
    assert_eq!(s3, Some(UiSound::Tab));
    const { assert!(SLOT_MIN >= 36.0) };
}

#[test]
fn reduced_motion_and_toast_stacking_behave_cleanly() {
    let mut toggle = ToggleState::new(false);
    toggle.set_on(true, true);
    assert!(!toggle.is_settling());
    assert!(!toggle.tick(0.016, true));

    let mut a = list(Look::Dark);
    let mut b = list(Look::Dark);
    draw_flow_bar(
        &mut a,
        Rect::new(0.0, 0.0, 100.0, 12.0),
        0.4,
        FlowState::Running,
        0.1,
        true,
    );
    draw_flow_bar(
        &mut b,
        Rect::new(0.0, 0.0, 100.0, 12.0),
        0.4,
        FlowState::Running,
        0.8,
        true,
    );
    assert_eq!(
        a.cmds, b.cmds,
        "reduced_motion 下工艺箭流不应随相位产生动态变化"
    );

    let mut stack = ToastStack::new();
    stack.push("A", NoticeLevel::Info);
    stack.push("A", NoticeLevel::Info);
    stack.push("B", NoticeLevel::Success);
    stack.push("C", NoticeLevel::Warning);
    stack.push("D", NoticeLevel::Error);
    stack.push("E", NoticeLevel::Info);
    assert_eq!(stack.visible().len(), MAX_VISIBLE_TOASTS);
    assert_eq!(stack.visible()[0].count, 2);
    assert_eq!(stack.queued_len(), 2);
    assert!(
        !stack.tick(0.05, true),
        "reduced_motion 在滞留期内不应持续产生脏帧"
    );

    let mut out = list(Look::Dark);
    draw_toasts(
        &mut out,
        Rect::new(0.0, 0.0, 300.0, 200.0),
        &stack,
        true,
        Breakpoint::Standard,
    );
    assert!(out
        .cmds
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { text, .. } if text == "+2")));

    // 4 级语义 NoticeQueue 兼容回归。
    let mut q = NoticeQueue::new();
    let t0 = Instant::now();
    q.push_level_dedup("过载", NoticeLevel::Error, Duration::from_secs(2), t0);
    q.push_level_dedup("过载", NoticeLevel::Error, Duration::from_secs(2), t0);
    q.push_level_dedup("完成", NoticeLevel::Success, Duration::from_secs(2), t0);
    assert_eq!(q.len(), 2);
    assert_eq!(q.current_with_level(t0), Some(("过载", NoticeLevel::Error)));
    q.dismiss(t0);
    assert_eq!(
        q.current_with_level(t0),
        Some(("完成", NoticeLevel::Success))
    );
}
