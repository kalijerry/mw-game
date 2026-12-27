//! 盘位上的优先级和指定种类记号。

use super::DriveDisk;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::FONT_MICRO;

pub(super) fn signed(level: i8) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// 盘位上的两个小记号：左上角是非零的优先级，右上角是指定了种类。
pub(super) fn disk_marks(out: &mut DrawList, r: Rect, d: &DriveDisk) {
    let color = out.look.tokens().func_vault.fg;
    let mut mark = |x: f32, text: String, align: Align| {
        out.styled_text(
            x,
            r.y + 2.0,
            text,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            color,
            align,
        );
    };
    if d.priority != 0 {
        mark(r.x + 3.0, signed(d.priority), Align::Left);
    }
    if d.partition.is_some() {
        mark(r.right() - 3.0, "*".into(), Align::Right);
    }
}
