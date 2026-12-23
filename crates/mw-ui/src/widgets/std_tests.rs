//! 标准控件库三档外观、几何非负与裁切闭合单元测试。

use mw_items::ItemId;

use super::*;
use crate::draw::{Color, DrawCmd, DrawList, Rect};
use crate::keybinds::gamepad::PadButton;
use crate::keybinds::pad_adapter::InputPromptMode;
use crate::measure::FallbackMeasure;
use crate::notice::NoticeLevel;
use crate::skin::Look;
use crate::tokens::Breakpoint;

fn list(look: Look) -> DrawList {
    DrawList {
        look,
        ..Default::default()
    }
}

fn assert_valid_cmds(cmds: &[DrawCmd], ctx: &str) {
    assert!(!cmds.is_empty(), "{ctx}: 应产出绘制命令");
    let mut clip_depth = 0_i32;
    for cmd in cmds {
        match cmd {
            DrawCmd::Fill { rect, .. }
            | DrawCmd::Frame { rect, .. }
            | DrawCmd::FillRounded { rect, .. }
            | DrawCmd::FrameRounded { rect, .. }
            | DrawCmd::Gradient { rect, .. }
            | DrawCmd::Shadow { rect, .. }
            | DrawCmd::HighlightEdge { rect, .. }
            | DrawCmd::Icon { rect, .. }
            | DrawCmd::Item { rect, .. } => {
                assert!(rect.w >= 0.0 && rect.h >= 0.0, "{ctx}: 非法负尺寸 {rect:?}");
            }
            DrawCmd::PushClip { rect } => {
                assert!(rect.w >= 0.0 && rect.h >= 0.0, "{ctx}: 裁切负尺寸 {rect:?}");
                clip_depth += 1;
            }
            DrawCmd::PopClip => {
                clip_depth -= 1;
                assert!(clip_depth >= 0, "{ctx}: PopClip 多于 PushClip");
            }
            DrawCmd::Arc { radius, .. } => assert!(*radius >= 0.0, "{ctx}: 负圆弧半径"),
            DrawCmd::Sector {
                inner_radius,
                outer_radius,
                ..
            } => assert!(
                *inner_radius >= 0.0 && *outer_radius >= *inner_radius,
                "{ctx}"
            ),
            _ => {}
        }
    }
    assert_eq!(clip_depth, 0, "{ctx}: PushClip 与 PopClip 未成对闭合");
}

pub(super) fn sample_items() -> Vec<PickerItem> {
    vec![
        PickerItem {
            id: ItemId(1),
            key: "iron_ingot".into(),
            name: "铁锭".into(),
            category: "金属".into(),
            count: 64,
            color: Color::rgb(0xc8cbd0),
        },
        PickerItem {
            id: ItemId(2),
            key: "copper_coil".into(),
            name: "铜线圈".into(),
            category: "电子".into(),
            count: 12,
            color: Color::rgb(0xd98040),
        },
        PickerItem {
            id: ItemId(3),
            key: "water_cell".into(),
            name: "冷却液罐".into(),
            category: "流体".into(),
            count: 1,
            color: Color::rgb(0x4aa3e8),
        },
    ]
}

#[test]
fn all_new_widgets_render_valid_geometry_across_three_looks() {
    let measure = FallbackMeasure;
    let items = sample_items();
    let picker = ItemPickerState {
        query: "c".into(),
        categories: vec!["全部".into(), "金属".into(), "电子".into()],
        search_focused: true,
        ..ItemPickerState::default()
    };
    let toggle = ToggleState::new(true);
    let seg = SegmentedState::new(1);
    let mut modal = ModalState::default();
    modal.open(ModalTone::Danger, true);
    let mut toasts = ToastStack::new();
    toasts.push("信息", NoticeLevel::Info);
    toasts.push("成功", NoticeLevel::Success);
    toasts.push("告警", NoticeLevel::Warning);
    toasts.push("错误", NoticeLevel::Error);
    let modal_spec = ModalSpec {
        title: "急停确认",
        body: "立即切断反应堆主回路？",
        cancel_label: "取消",
        confirm_label: "急停",
        tone: ModalTone::Danger,
        breakpoint: Breakpoint::Standard,
    };

    for look in [Look::Dark, Look::Light, Look::Classic] {
        let mut out = list(look);
        for variant in [
            ButtonVariant::Primary,
            ButtonVariant::Secondary,
            ButtonVariant::Ghost,
            ButtonVariant::Danger,
        ] {
            draw_button(
                &mut out,
                Rect::new(0.0, 0.0, 96.0, 32.0),
                "按钮",
                &ButtonOptions {
                    variant,
                    state: ButtonState {
                        hover: true,
                        focused: true,
                        ..ButtonState::default()
                    },
                    ..ButtonOptions::default()
                },
            );
        }
        draw_toggle(&mut out, Rect::new(0.0, 40.0, 40.0, 22.0), &toggle, false);
        draw_segmented(
            &mut out,
            Rect::new(0.0, 70.0, 180.0, 28.0),
            &["低", "中", "高"],
            &seg,
            false,
        );
        tab_styled(
            &mut out,
            Rect::new(0.0, 104.0, 80.0, 24.0),
            "概览",
            TabLayout::Horizontal,
            true,
            false,
            true,
        );
        tab_styled(
            &mut out,
            Rect::new(84.0, 104.0, 80.0, 24.0),
            "电网",
            TabLayout::Sidebar,
            true,
            false,
            false,
        );
        slider_with_ticks(
            &mut out,
            Rect::new(0.0, 134.0, 160.0, 22.0),
            0.65,
            "65%",
            5,
            true,
            true,
            true,
            Breakpoint::Standard,
        );
        let clear = search_field(
            &mut out,
            Rect::new(0.0, 162.0, 160.0, 24.0),
            "铁锭",
            "搜索",
            true,
            true,
            &measure,
            Breakpoint::Standard,
        );
        assert!(clear.is_some());
        let vp = ScrollViewport::new(Rect::new(0.0, 190.0, 120.0, 40.0), 120.0);
        vp.draw(&mut out, true, |out, clip, off| {
            out.fill(
                Rect::new(clip.x, clip.y - off, clip.w, 20.0),
                Color::rgb(0x445566),
            );
        });
        draw_fluid_bar(
            &mut out,
            Rect::new(170.0, 0.0, 36.0, 120.0),
            &FluidBarSpec {
                amount: 12400.0,
                capacity: 16000.0,
                ..FluidBarSpec::default()
            },
        );
        draw_fluid_bar(
            &mut out,
            Rect::new(210.0, 0.0, 120.0, 24.0),
            &FluidBarSpec {
                orientation: FluidBarOrientation::Horizontal,
                amount: 0.0,
                capacity: 16000.0,
                ..FluidBarSpec::default()
            },
        );
        for flow in [FlowState::Running, FlowState::Paused, FlowState::Blocked] {
            draw_flow_bar(
                &mut out,
                Rect::new(210.0, 30.0, 100.0, 14.0),
                0.5,
                flow,
                0.3,
                false,
            );
        }
        let thresholds = [
            ArcThreshold {
                up_to: 0.7,
                color: Color::rgb(0x5ac278),
            },
            ArcThreshold {
                up_to: 1.0,
                color: Color::rgb(0xf06a6a),
            },
        ];
        draw_arc_gauge(
            &mut out,
            Rect::new(210.0, 50.0, 72.0, 72.0),
            &ArcGaugeSpec {
                value: 78.0,
                unit: "MW",
                value_text: "78",
                thresholds: &thresholds,
                ..ArcGaugeSpec::default()
            },
        );
        draw_sparkline(
            &mut out,
            Rect::new(290.0, 50.0, 120.0, 48.0),
            &[SparkSeries {
                samples: &[12.0, 18.0, 14.0, 24.0],
                color: Color::rgb(0x35d2e0),
            }],
            "MW",
            true,
        );
        let _ = draw_item_picker(
            &mut out,
            Rect::new(0.0, 240.0, 220.0, 160.0),
            &items,
            &picker,
            &measure,
            Breakpoint::Standard,
        );
        draw_keycap(&mut out, 0.0, 410.0, "Shift", &measure);
        draw_pad_badge(&mut out, 60.0, 410.0, PadButton::LeftBumper, &measure);
        draw_input_prompt(
            &mut out,
            100.0,
            410.0,
            InputPromptMode::Gamepad,
            "E",
            PadButton::South,
            "交互",
            &measure,
        );
        draw_modal(
            &mut out,
            Rect::new(0.0, 0.0, 640.0, 480.0),
            &modal_spec,
            &modal,
            true,
        );
        draw_toasts(
            &mut out,
            Rect::new(320.0, 12.0, 300.0, 200.0),
            &toasts,
            true,
            Breakpoint::Standard,
        );
        assert_valid_cmds(&out.cmds, &format!("{look:?}"));
    }
}
