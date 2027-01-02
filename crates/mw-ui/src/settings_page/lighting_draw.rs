//! “光影”页签自己的三种控件：渲染器卡片、重启提示行和固定画质说明。

use super::layout::Geometry;
use super::lighting::{note, restart_button, state_key};
use super::Pending;
use crate::draw::{Align, Corners, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::settings::{Renderer, RendererState, Settings};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_MICRO, FONT_TITLE};
use crate::widgets::{
    draw_button, draw_focus_ring, text_width_at, wrap_at, ButtonOptions, ButtonState, ButtonVariant,
};

const LINE_H: f32 = FONT_CAPTION + 4.0;

pub(super) fn draw_card(
    out: &mut DrawList,
    r: Rect,
    renderer: Renderer,
    hover: bool,
    focused: bool,
    s: &Settings,
) {
    let tokens = out.look.tokens();
    let selected = s.chosen_renderer() == renderer;
    let corners = corners(out);
    let bg = if selected || hover {
        tokens.surface_elevated
    } else {
        tokens.surface_recessed.with_alpha(150)
    };
    out.fill_rounded(r, corners, bg);
    let (border, width) = if selected {
        (tokens.accent_primary.fg, 1.5)
    } else {
        (tokens.border_subtle, 1.0)
    };
    out.frame_rounded(r, corners, border, width);

    let body = Rect::new(r.x + 10.0, r.y + 8.0, r.w - 20.0, r.h - 16.0);
    let state = s.renderer_state(renderer);
    let mut title_w = body.w;
    if let Some(key) = state_key(state) {
        let label = tr(key);
        let w = text_width_at(&label, FONT_MICRO) + 12.0;
        let chip = Rect::new(body.right() - w, body.y - 1.0, w, 16.0);
        let color = if state == RendererState::InUse {
            tokens.accent_primary
        } else {
            tokens.func_power
        };
        out.fill_rounded(chip, Radius::R4.corners(), color.bg);
        out.frame_rounded(chip, Radius::R4.corners(), color.border, 1.0);
        out.styled_text(
            chip.x + chip.w * 0.5,
            chip.y + (chip.h - FONT_MICRO) * 0.5,
            label,
            FONT_MICRO,
            FontStyle::Semibold,
            None,
            color.fg,
            Align::Center,
        );
        title_w -= w + 6.0;
    }
    out.styled_text(
        body.x,
        body.y,
        renderer.name(),
        FONT_TITLE,
        FontStyle::Semibold,
        Some(title_w.max(40.0)),
        tokens.text_primary,
        Align::Left,
    );
    let text = |part: &str| tr(&format!("settings.renderer.{}.{part}", renderer.key()));
    let mut y = body.y + 22.0;
    for (part, color) in [
        ("look", tokens.text_primary),
        ("needs", tokens.text_secondary),
    ] {
        for line in wrap_at(&text(part), body.w, FONT_CAPTION) {
            out.styled_text(
                body.x,
                y,
                line,
                FONT_CAPTION,
                FontStyle::Regular,
                Some(body.w),
                color,
                Align::Left,
            );
            y += LINE_H;
        }
        y += 3.0;
    }
    if focused {
        draw_focus_ring(out, r);
    }
}

/// `(hover, focused, reduced)` 依次是按钮悬停、焦点和减弱动态效果。
pub(super) fn draw_restart(
    out: &mut DrawList,
    r: Rect,
    why: Pending,
    (hover, focused, reduced): (bool, bool, bool),
    s: &Settings,
    g: &Geometry,
) {
    let tokens = out.look.tokens();
    let corners = corners(out);
    out.fill_rounded(r, corners, tokens.func_power.bg);
    out.frame_rounded(r, corners, tokens.func_power.border, 1.0);
    let button = restart_button(r);
    let text = match why {
        Pending::Renderer => tr_args(
            "settings.restart.renderer",
            &[("name", &s.chosen_renderer().name())],
        ),
        Pending::Device => tr("settings.restart.device"),
    };
    out.styled_text(
        r.x + 10.0,
        r.y + (r.h - FONT_BODY) * 0.5,
        text,
        FONT_BODY,
        FontStyle::Regular,
        Some((button.x - r.x - 18.0).max(20.0)),
        tokens.text_primary,
        Align::Left,
    );
    let opts = ButtonOptions {
        variant: ButtonVariant::Primary,
        state: ButtonState {
            hover,
            focused,
            ..ButtonState::default()
        },
        reduced_motion: reduced,
        breakpoint: g.breakpoint,
        ..ButtonOptions::default()
    };
    draw_button(out, button, &tr("settings.restart.button"), &opts);
}

pub(super) fn draw_note(out: &mut DrawList, r: Rect, focused: bool, s: &Settings) {
    let tokens = out.look.tokens();
    let corners = corners(out);
    out.fill_rounded(r, corners, tokens.surface_recessed.with_alpha(150));
    out.frame_rounded(r, corners, tokens.border_subtle, 1.0);
    let lines = wrap_at(&note(s), r.w - 20.0, FONT_CAPTION);
    let top = r.y + (r.h - LINE_H * lines.len() as f32) * 0.5 + 1.0;
    for (i, line) in lines.into_iter().enumerate() {
        out.styled_text(
            r.x + 10.0,
            top + i as f32 * LINE_H,
            line,
            FONT_CAPTION,
            FontStyle::Regular,
            Some(r.w - 20.0),
            tokens.text_secondary,
            Align::Left,
        );
    }
    if focused {
        draw_focus_ring(out, r);
    }
}

fn corners(out: &DrawList) -> Corners {
    if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    }
}
