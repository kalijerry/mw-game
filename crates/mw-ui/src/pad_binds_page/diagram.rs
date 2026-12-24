//! 标准化矢量手柄示意图（纯 `DrawCmd` 原语，无第三方品牌标志）。
//!
//! 展示 L1/R1/L2/R2、十字键、ABXY、摇杆按下与 Start/Select 映射，
//! 并随左侧悬停或选中动作实时高亮对应按键。

use super::entries::PadRow;
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::keybinds::gamepad::{PadButton, PadScene};
use crate::measure::FallbackMeasure;
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::draw_pad_badge;

/// 手柄示意图中可高亮按键的相对坐标 `(按钮, 归一化X, 归一化Y)`。
const BUTTON_SPOTS: [(PadButton, f32, f32); 16] = [
    (PadButton::LeftTrigger, 0.22, 0.14),
    (PadButton::RightTrigger, 0.78, 0.14),
    (PadButton::LeftBumper, 0.22, 0.26),
    (PadButton::RightBumper, 0.78, 0.26),
    (PadButton::Select, 0.42, 0.42),
    (PadButton::Start, 0.58, 0.42),
    (PadButton::DpadUp, 0.24, 0.44),
    (PadButton::DpadDown, 0.24, 0.62),
    (PadButton::DpadLeft, 0.14, 0.53),
    (PadButton::DpadRight, 0.34, 0.53),
    (PadButton::North, 0.76, 0.44),
    (PadButton::South, 0.76, 0.62),
    (PadButton::West, 0.66, 0.53),
    (PadButton::East, 0.86, 0.53),
    (PadButton::LeftStick, 0.36, 0.76),
    (PadButton::RightStick, 0.64, 0.76),
];

/// 在 `area` 内绘制标准化手柄示意图与当前场景的选中动作高亮。
pub(super) fn draw_diagram(
    out: &mut DrawList,
    area: Rect,
    scene: PadScene,
    rows: &[PadRow],
    s: &Settings,
    highlighted: Option<PadButton>,
    selected_label: Option<&str>,
) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let rad = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.fill_rounded(area, rad, tokens.surface_recessed);
    out.frame_rounded(area, rad, tokens.border_subtle, 1.0);
    out.styled_text(
        area.x + 10.0,
        area.y + 8.0,
        crate::i18n::tr("ui.pad.diagram_title"),
        FONT_TITLE,
        FontStyle::Semibold,
        Some((area.w - 20.0).max(40.0)),
        tokens.text_primary,
        Align::Left,
    );

    let body = Rect::new(
        area.x + 14.0,
        area.y + 34.0,
        (area.w - 28.0).max(80.0),
        (area.h - 90.0).max(90.0),
    );
    // 手柄轮廓：主体胶囊 + 左右握把矢量折线。
    let shell = Rect::new(
        body.x + body.w * 0.08,
        body.y + body.h * 0.24,
        body.w * 0.84,
        body.h * 0.56,
    );
    let shell_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R3.corners()
    };
    out.fill_rounded(shell, shell_r, tokens.surface_base);
    if !classic {
        out.highlight_edge(shell, shell_r, tokens.border_highlight);
    }
    out.frame_rounded(shell, shell_r, tokens.border_default, 1.5);

    // 底部左右握把轮廓。
    let grip_l = Rect::new(shell.x + 4.0, shell.bottom() - 16.0, shell.w * 0.22, 30.0);
    let grip_r = Rect::new(
        shell.right() - shell.w * 0.22 - 4.0,
        shell.bottom() - 16.0,
        shell.w * 0.22,
        30.0,
    );
    for grip in [grip_l, grip_r] {
        out.fill_rounded(grip, shell_r, tokens.surface_base);
        out.frame_rounded(grip, shell_r, tokens.border_default, 1.0);
    }

    let measure = FallbackMeasure;
    for &(btn, nx, ny) in &BUTTON_SPOTS {
        let cx = body.x + body.w * nx;
        let cy = body.y + body.h * ny;
        let is_hi = highlighted == Some(btn);
        let bound_count = rows
            .iter()
            .filter(|r| r.button(&s.pad_binds, scene) == Some(btn))
            .count();
        let bx = (cx - 12.0).clamp(body.x, body.right() - 26.0);
        let by = (cy - 10.0).clamp(body.y, body.bottom() - 20.0);
        let badge_r = draw_pad_badge(out, bx, by, btn, &measure);
        if is_hi {
            let ring_r = if classic {
                Radius::R0.corners()
            } else {
                Radius::R4.corners()
            };
            out.frame_rounded(badge_r.inset(-2.0), ring_r, tokens.border_focus, 2.0);
        } else if bound_count > 1 {
            out.frame_rounded(
                badge_r.inset(-1.0),
                Radius::R2.corners(),
                tokens.func_danger.fg,
                1.5,
            );
        }
    }

    // 底部当前按键绑定摘要。
    let summary_y = area.bottom() - 44.0;
    let footer = Rect::new(area.x + 8.0, summary_y, (area.w - 16.0).max(40.0), 36.0);
    out.fill_rounded(footer, rad, tokens.surface_elevated);
    out.frame_rounded(footer, rad, tokens.border_subtle, 1.0);
    let summary = match (highlighted, selected_label) {
        (Some(btn), Some(act)) => format!("{}  →  {}", btn.label(), act),
        (Some(btn), None) => {
            let mapped = rows
                .iter()
                .find(|r| r.button(&s.pad_binds, scene) == Some(btn))
                .map(|r| r.label())
                .unwrap_or_else(|| crate::i18n::tr("ui.pad.unbound"));
            format!("{}  →  {}", btn.label(), mapped)
        }
        _ => crate::i18n::tr("ui.pad.diagram_hint"),
    };
    out.styled_text(
        footer.x + 8.0,
        footer.y + (footer.h - FONT_CAPTION) * 0.5,
        summary,
        FONT_CAPTION,
        if highlighted.is_some() {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        },
        Some((footer.w - 16.0).max(20.0)),
        if highlighted.is_some() {
            tokens.accent_primary.fg
        } else {
            tokens.text_secondary
        },
        Align::Left,
    );
    let _ = FONT_MICRO;
}
