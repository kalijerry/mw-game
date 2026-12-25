//! 「玻璃」外观的形状换算：把各窗口给的小圆角和直角方块统一换成大圆角。
//!
//! 窗口代码仍按 [`crate::tokens::Radius`] 阶梯取值，只在写入绘制命令时换算，
//! 其他外观原样通过。

use super::primitives::Corners;
use super::{Color, DrawCmd, Rect};
use crate::skin::Look;

/// 细于这个边长的方块是分隔线、刻度或填充条，保持直角。
const THIN: f32 = 10.0;
/// 高于这个边长的方块当作整块面板。
const PANEL_MIN: f32 = 96.0;
/// 未登记颜色的方块超过这个边长时可能是整屏遮罩或画面，不改形状。
const LOOSE_MAX: f32 = 64.0;

const SLOT_R: f32 = 6.0;
const CONTROL_R: f32 = 9.0;
const PANEL_R: f32 = 16.0;

fn soften_px(r: f32) -> f32 {
    if r <= 0.0 {
        0.0
    } else if r <= 2.0 {
        SLOT_R
    } else if r <= 4.0 {
        CONTROL_R
    } else if r <= 8.0 {
        PANEL_R
    } else {
        r
    }
}

/// 圆角阶梯在当前外观下的实际半径。
pub(crate) fn soften(look: Look, c: Corners) -> Corners {
    if look != Look::Glass {
        return c;
    }
    Corners {
        tl: soften_px(c.tl),
        tr: soften_px(c.tr),
        br: soften_px(c.br),
        bl: soften_px(c.bl),
    }
}

/// 直角方块在「玻璃」下该用的圆角；`None` 表示照旧画直角。
///
/// `surface` 表示颜色是登记过的面板、格子或按钮底色。
fn box_radius(look: Look, rect: Rect, surface: bool) -> Option<Corners> {
    let side = rect.w.min(rect.h);
    if look != Look::Glass || side < THIN || (!surface && side > LOOSE_MAX) {
        return None;
    }
    Some(Corners::all(if side >= PANEL_MIN {
        PANEL_R
    } else {
        SLOT_R
    }))
}

/// 顶边受光线：大圆角下只画顶边，左边不画。
pub(crate) fn top_line(look: Look, rect: Rect, radius: Corners) -> Option<Rect> {
    if look != Look::Glass {
        return None;
    }
    let r = soften(look, radius);
    let cap = rect.h.min(rect.w) * 0.5;
    let (l, right) = (r.tl.min(cap), r.tr.min(cap));
    Some(Rect::new(
        rect.x + l,
        rect.y,
        (rect.w - l - right).max(0.0),
        1.0,
    ))
}

/// 直角填充命令；「玻璃」下按大小换成圆角。
pub(crate) fn fill_cmd(look: Look, rect: Rect, color: Color) -> DrawCmd {
    match box_radius(look, rect, is_surface(look, color)) {
        Some(radius) => DrawCmd::FillRounded {
            rect,
            radius,
            color,
        },
        None => DrawCmd::Fill { rect, color },
    }
}

/// 直角描边命令；「玻璃」下圆角与同尺寸的填充一致。
pub(crate) fn frame_cmd(look: Look, rect: Rect, color: Color, width: f32) -> DrawCmd {
    match box_radius(look, rect, true) {
        Some(radius) => DrawCmd::FrameRounded {
            rect,
            radius,
            color,
            width,
        },
        None => DrawCmd::Frame { rect, color, width },
    }
}

/// 颜色是否是「玻璃」色板里的某种底色。
fn is_surface(look: Look, c: Color) -> bool {
    look.palette().is_some_and(|p| {
        [p.panel, p.well, p.well_hover, p.button, p.band]
            .iter()
            .any(|s| s.with_alpha(c.3) == c)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::draw::DrawList;
    use crate::theme::{PANEL, SCRIM};

    fn list(look: Look) -> DrawList {
        let mut out = DrawList::default();
        out.set_look(look);
        out
    }

    #[test]
    fn square_panels_turn_round_only_in_glass() {
        let r = Rect::new(0.0, 0.0, 200.0, 160.0);
        for look in [Look::Dark, Look::Light, Look::Classic, Look::Raw] {
            let mut out = list(look);
            out.fill(r, PANEL);
            assert!(matches!(out.cmds[0], DrawCmd::Fill { .. }), "{look:?}");
        }
        let mut out = list(Look::Glass);
        out.fill(r, PANEL);
        assert!(matches!(out.cmds[0], DrawCmd::FillRounded { radius, .. } if radius.tl == PANEL_R));
    }

    #[test]
    fn scrims_and_hairlines_stay_square() {
        let mut out = list(Look::Glass);
        out.fill(Rect::new(0.0, 0.0, 1280.0, 720.0), SCRIM);
        out.fill(Rect::new(0.0, 0.0, 200.0, 1.0), PANEL);
        assert!(out.cmds.iter().all(|c| matches!(c, DrawCmd::Fill { .. })));
    }
}
