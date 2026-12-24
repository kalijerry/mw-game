//! 加载页绘制逻辑：「暮锻曜仪」居中 E2 卡片、阶段步骤点、等宽百分比与平滑流光进度条。

use super::{
    LoadingScreen, LoadingState, BAR_H, HEAD_H, LINE_H, MAX_LOADING_FRACTION, SHEEN_WIDTH,
    TOTAL_STEPS,
};
use crate::draw::{Align, DrawList, FontStyle, GradientDir, IconKind, Rect};
use crate::keybinds::gamepad::PadButton;
use crate::measure::FallbackMeasure;
use crate::settings::Settings;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_BODY, FONT_CAPTION, FONT_H2, FONT_MICRO};
use crate::widgets::{draw_button, draw_input_prompt, ButtonOptions, ButtonState, ButtonVariant};

impl LoadingScreen {
    /// 输出加载页绘制命令（零发声，支持「减弱动态效果」关闭流光与平滑滞后）。
    pub fn draw(&self, size: (f32, f32), settings: &Settings, out: &mut DrawList) {
        out.look = settings.look();
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let reduced = settings.accessibility.reduces_motion();
        let bp = Breakpoint::from_size(size.0, size.1);
        let panel_r = if classic {
            Radius::R0.corners()
        } else {
            Radius::R3.corners()
        };

        out.gradient(
            Rect::new(0.0, 0.0, size.0, size.1),
            Radius::R0.corners(),
            GradientDir::Vertical,
            tokens.bg_scrim.with_alpha(120),
            tokens.bg_scrim.with_alpha(190),
        );

        let p = self.panel_rect(size);
        if !classic {
            if let Some(sh) = Elevation::E3.shadow(panel_r) {
                out.shadow(p, sh);
            }
        }
        out.skin("panel_menu", p, |out| {
            out.fill_rounded(p, panel_r, tokens.surface_base.with_alpha(242));
            if !classic {
                out.highlight_edge(p, panel_r, tokens.border_highlight);
            }
            out.frame_rounded(p, panel_r, tokens.border_default, 1.5);
        });
        out.styled_text(
            p.x + PAD,
            p.y + 12.0,
            crate::i18n::tr(self.state.kind.title_key()),
            FONT_H2,
            FontStyle::Semibold,
            Some((p.w - 96.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        let cur_step = Self::phase_step(self.state.phase);
        out.styled_text(
            p.right() - PAD,
            p.y + 14.0,
            crate::i18n::tr_args(
                "ui.loading.step",
                &[
                    ("cur", &cur_step.to_string()),
                    ("total", &TOTAL_STEPS.to_string()),
                ],
            ),
            FONT_MICRO,
            FontStyle::MonoNumeric,
            None,
            tokens.text_secondary,
            Align::Right,
        );

        let step_y = p.y + HEAD_H;
        let step_w = ((p.w - 2.0 * PAD - 16.0) / TOTAL_STEPS as f32).max(16.0);
        for s in 1..=TOTAL_STEPS {
            let sr = Rect::new(
                p.x + PAD + (s - 1) as f32 * (step_w + 4.0),
                step_y,
                step_w,
                4.0,
            );
            let c = if s < cur_step {
                tokens.func_logistics.fg
            } else if s == cur_step {
                tokens.accent_primary.fg
            } else {
                tokens.surface_recessed
            };
            out.fill_rounded(sr, Radius::R4.corners(), c);
        }

        let mut y = step_y + 14.0;
        let frac = self.state.displayed_fraction().map(|raw| {
            if reduced {
                raw
            } else if self.smooth_frac.value() > 0.001 {
                self.smooth_frac.value().clamp(0.0, MAX_LOADING_FRACTION)
            } else {
                raw
            }
        });
        out.styled_text(
            p.x + PAD,
            y,
            self.state.phase_text(),
            FONT_BODY,
            FontStyle::Regular,
            Some((p.w - 2.0 * PAD - 56.0).max(60.0)),
            tokens.text_primary,
            Align::Left,
        );
        if let Some(f) = frac {
            out.styled_text(
                p.right() - PAD,
                y,
                format!("{:3.0}%", (f * 100.0).floor()),
                FONT_BODY,
                FontStyle::MonoNumeric,
                None,
                tokens.accent_primary.fg,
                Align::Right,
            );
        }
        y += LINE_H;
        draw_loading_bar(
            out,
            Rect::new(p.x + PAD, y, p.w - 2.0 * PAD, BAR_H),
            &self.state,
            frac,
            reduced,
        );
        y += BAR_H + PAD;
        if let Some(detail) = &self.state.detail {
            out.icon(
                Rect::new(p.x + PAD, y + 1.0, 12.0, 12.0),
                IconKind::Warn,
                tokens.func_power.fg,
            );
            out.styled_text(
                p.x + PAD + 16.0,
                y,
                detail,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((p.w - 2.0 * PAD - 16.0).max(40.0)),
                tokens.func_power.fg,
                Align::Left,
            );
        }

        let btn = self.button_rect(size);
        let opts = ButtonOptions {
            variant: ButtonVariant::Secondary,
            state: ButtonState {
                hover: btn.contains(self.pointer.0, self.pointer.1),
                focused: self.focus,
                ..ButtonState::default()
            },
            reduced_motion: reduced,
            breakpoint: bp,
            ..ButtonOptions::default()
        };
        draw_button(out, btn, &crate::i18n::tr("ui.loading.cancel"), &opts);
        if size.0 >= 520.0 && p.bottom() + 28.0 <= size.1 {
            let measure = FallbackMeasure;
            draw_input_prompt(
                out,
                p.x + p.w * 0.5 - 36.0,
                p.bottom() + 8.0,
                self.prompt_mode,
                "Esc",
                PadButton::East,
                &crate::i18n::tr("ui.loading.cancel"),
                &measure,
            );
        }
    }
}

fn draw_loading_bar(
    out: &mut DrawList,
    rect: Rect,
    state: &LoadingState,
    frac: Option<f32>,
    reduced: bool,
) {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    out.skin("bar_bg", rect, |out| {
        out.fill_rounded(rect, rad, tokens.surface_recessed);
        out.frame_rounded(rect, rad, tokens.border_default, 1.0);
    });
    match frac {
        Some(f) => {
            let fill_w = (rect.w * f.clamp(0.0, MAX_LOADING_FRACTION)).max(0.0);
            if fill_w > 0.0 {
                let fill_r = Rect::new(rect.x, rect.y, fill_w, rect.h);
                out.gradient(
                    fill_r,
                    rad,
                    GradientDir::Horizontal,
                    tokens.accent_dim,
                    tokens.accent_primary.fg,
                );
                if !reduced {
                    let sheen_w = (rect.w * SHEEN_WIDTH).min(fill_w);
                    let sx = rect.x + (fill_w - sheen_w).max(0.0) * state.sheen_offset();
                    out.fill_rounded(
                        Rect::new(sx, rect.y, sheen_w, rect.h),
                        rad,
                        tokens.text_primary.with_alpha(90),
                    );
                }
            }
        }
        None => {
            let (start, width) = if reduced {
                (0.0, 0.35)
            } else {
                state.indeterminate_segment()
            };
            out.fill_rounded(
                Rect::new(rect.x + rect.w * start, rect.y, rect.w * width, rect.h),
                rad,
                tokens.accent_primary.fg,
            );
        }
    }
}
