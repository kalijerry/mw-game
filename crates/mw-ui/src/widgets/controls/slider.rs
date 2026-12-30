//! 滑块控件：通用滑条与带刻度刻痕、悬停放大把手、等宽读数的标准滑块。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Breakpoint, Radius, FONT_CAPTION};
use crate::ui_audio::UiSound;
use crate::widgets::button::draw_double_focus_ring;

/// 判断滑块比例变化是否跨越刻度，跨越时返回 [`UiSound::Tick`]。
pub fn slider_tick_sound(prev: f32, next: f32, ticks: usize) -> Option<UiSound> {
    if ticks < 2 {
        return None;
    }
    let steps = (ticks - 1) as f32;
    let p_in = if prev.is_finite() { prev } else { 0.0 };
    let n_in = if next.is_finite() { next } else { 0.0 };
    let p = (p_in.clamp(0.0, 1.0) * steps).round() as i32;
    let n = (n_in.clamp(0.0, 1.0) * steps).round() as i32;
    (p != n).then_some(UiSound::Tick)
}

/// 通用横向滑条：轨道居中，带高对比度把手与悬停/禁用反馈。
pub fn slider(out: &mut DrawList, track: Rect, fraction: f32, hover: bool, enabled: bool) {
    if track.w <= 0.0 || track.h <= 0.0 {
        return;
    }
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rail_h = track.h.min(6.0);
    let rail = Rect::new(track.x, track.y + (track.h - rail_h) / 2.0, track.w, rail_h);
    out.skin("bar_bg", rail, |out| {
        out.fill(rail, SLOT);
        out.frame(rail, PANEL_EDGE, 1.0);
    });
    let fill_c = if !enabled {
        PANEL_LIGHT
    } else if hover {
        ACCENT
    } else {
        ACCENT_DIM
    };
    out.fill(Rect::new(rail.x, rail.y, rail.w * f, rail.h), fill_c);

    let thumb_w = track.w.min(8.0);
    let thumb_h = track.h.clamp(rail_h, 16.0);
    let cx = rail.x + rail.w * f;
    let max_x = (track.right() - thumb_w).max(track.x);
    let tx = (cx - thumb_w / 2.0).clamp(track.x, max_x);
    let thumb = Rect::new(tx, track.y + (track.h - thumb_h) / 2.0, thumb_w, thumb_h);
    out.skin("toggle_knob", thumb, |out| {
        if let Some(p) = out.look.palette().filter(|_| out.look == Look::Light) {
            let edge = if hover && enabled { p.accent } else { p.ink };
            out.fill(thumb, p.button);
            out.frame(thumb, edge, if hover && enabled { 2.0 } else { 1.0 });
        } else {
            let edge = if hover && enabled { ACCENT } else { PANEL_EDGE };
            out.fill(thumb, if enabled { TEXT } else { TEXT_DIM });
            out.frame(thumb, edge, 1.0);
        }
    });
    crate::draw::hint_slider(out, track, f, "", enabled, hover, false);
}

/// 标准带刻度滑块：刻度刻痕、悬停放大把手、右侧等宽数字读数与焦点环（零发声）。
#[allow(clippy::too_many_arguments)]
pub fn slider_with_ticks(
    out: &mut DrawList,
    rect: Rect,
    fraction: f32,
    value_text: &str,
    ticks: usize,
    hover: bool,
    focused: bool,
    enabled: bool,
    breakpoint: Breakpoint,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let readout_w = if value_text.is_empty() {
        0.0
    } else {
        52.0_f32.min(rect.w * 0.38)
    };
    let gap = if readout_w > 0.0 { 6.0 } else { 0.0 };
    let rail_area = Rect::new(rect.x, rect.y, (rect.w - readout_w - gap).max(0.0), rect.h);
    let f = if fraction.is_finite() {
        fraction.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rail_h = rail_area.h.min(6.0);
    let rail = Rect::new(
        rail_area.x,
        rail_area.y + (rail_area.h - rail_h) * 0.5,
        rail_area.w,
        rail_h,
    );
    let rail_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R4.corners()
    };
    out.skin("bar_bg", rail, |out| {
        out.fill_rounded(rail, rail_r, tokens.surface_recessed);
        out.frame_rounded(rail, rail_r, tokens.border_default, 1.0);
    });
    let fill_c = if !enabled {
        tokens.text_disabled
    } else {
        tokens.accent_primary.fg
    };
    out.fill_rounded(
        Rect::new(rail.x, rail.y, rail.w * f, rail.h),
        rail_r,
        fill_c,
    );

    if ticks >= 2 && rail.w > 4.0 {
        let tick_y = (rail.bottom() + 2.0).min(rect.bottom() - 2.0);
        for i in 0..ticks {
            let tx = rail.x + rail.w * (i as f32 / (ticks - 1) as f32);
            out.fill(Rect::new(tx - 0.5, tick_y, 1.0, 3.0), tokens.border_subtle);
        }
    }

    let base_d: f32 = if breakpoint == Breakpoint::Compact {
        18.0
    } else {
        14.0
    };
    let thumb_d = (if (hover || focused) && enabled {
        base_d + 2.0
    } else {
        base_d
    })
    .min(rail_area.w)
    .min(rail_area.h.max(base_d));
    let cx = rail.x + rail.w * f;
    let tx =
        (cx - thumb_d * 0.5).clamp(rail_area.x, (rail_area.right() - thumb_d).max(rail_area.x));
    let thumb = Rect::new(
        tx,
        rail_area.y + (rail_area.h - thumb_d) * 0.5,
        thumb_d,
        thumb_d,
    );
    let thumb_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R4.corners()
    };
    // 焦点框画在滑钮下面，内圈线不横穿滑钮。
    if focused && enabled {
        draw_double_focus_ring(out, rect, Radius::R2.corners(), tokens);
    }
    out.skin("toggle_knob", thumb, |out| {
        out.fill_rounded(
            thumb,
            thumb_r,
            if enabled {
                tokens.text_primary
            } else {
                tokens.text_disabled
            },
        );
        out.frame_rounded(
            thumb,
            thumb_r,
            if (hover || focused) && enabled {
                tokens.border_focus
            } else {
                tokens.border_default
            },
            if focused && enabled { 2.0 } else { 1.0 },
        );
    });

    if readout_w > 0.0 {
        out.styled_text(
            rect.right(),
            rect.y + (rect.h - FONT_CAPTION) * 0.5,
            value_text,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some(readout_w),
            if enabled {
                tokens.text_primary
            } else {
                tokens.text_disabled
            },
            Align::Right,
        );
    }
    crate::draw::hint_slider(out, rect, f, value_text, enabled, hover, focused);
}
