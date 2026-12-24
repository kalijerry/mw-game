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
mod all_new_widgets_render_valid_geometry_across_three_looks_ops;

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
