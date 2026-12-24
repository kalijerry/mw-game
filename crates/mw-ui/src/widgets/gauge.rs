//! 工艺流向进度条、弧形/环形矢量仪表与迷你折线图（火花线）控件组。
//!
//! 基于 `DrawCmd::Arc` / `Sector` / `Polyline` 构建，全部绘制函数零发声。

mod sparkline;
pub use sparkline::{draw_sparkline, SparkSeries};

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_MICRO, FONT_TITLE};

/// 工艺流向条语义状态。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FlowState {
    /// 正常运行（`func_process`）。
    #[default]
    Running,
    /// 暂停或待料（`func_power`）。
    Paused,
    /// 缺料或阻塞（`func_danger`）。
    Blocked,
}

/// 绘制工艺流向动画进度条（开启 `reduced_motion` 时输出静态清晰进度）。
pub fn draw_flow_bar(
    out: &mut DrawList,
    rect: Rect,
    progress: f32,
    state: FlowState,
    phase: f32,
    reduced_motion: bool,
) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let fg = match state {
        FlowState::Running => tokens.func_process.fg,
        FlowState::Paused => tokens.func_power.fg,
        FlowState::Blocked => tokens.func_danger.fg,
    };
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    out.skin("bar_bg", rect, |out| {
        out.fill_rounded(rect, radius, tokens.surface_recessed);
        out.frame_rounded(rect, radius, tokens.border_default, 1.0);
    });
    let inner = rect.inset(1.0);
    if inner.w > 0.0 && inner.h > 0.0 {
        out.with_clip(inner, |out| {
            let fill_w = (inner.w * p).max(0.0);
            if fill_w > 0.0 {
                let fill_r = Rect::new(inner.x, inner.y, fill_w, inner.h);
                out.skin("bar_progress", fill_r, |out| {
                    out.fill(fill_r, fg);
                });
            }
            // 沿生产方向流动的细箭纹（运行态且非减弱动态效果时按 phase 偏移）。
            let step = 12.0;
            let shift = if state == FlowState::Running && !reduced_motion && phase.is_finite() {
                phase.rem_euclid(1.0) * step
            } else {
                0.0
            };
            let arrow_c = if state == FlowState::Running && !reduced_motion {
                tokens.text_primary.with_alpha(175)
            } else {
                tokens.text_primary.with_alpha(95)
            };
            let cy = inner.y + inner.h * 0.5;
            let half_h = (inner.h * 0.36).max(2.0);
            let mut x = inner.x - step + shift;
            while x < inner.right() + step {
                out.polyline(
                    vec![
                        [x - 3.0, cy - half_h],
                        [x + 2.0, cy],
                        [x - 3.0, cy + half_h],
                    ],
                    arrow_c,
                    1.2,
                    false,
                );
                x += step;
            }
        });
    }
}

/// 弧形仪表阈值色段（`up_to` 为归一化终点 `0.0..=1.0`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ArcThreshold {
    /// 色段结束比例（`0.0..=1.0`）。
    pub up_to: f32,
    /// 该区间颜色。
    pub color: Color,
}

/// 弧形/环形矢量仪表绘制规格。
#[derive(Clone, Copy, Debug)]
pub struct ArcGaugeSpec<'a> {
    /// 当前数值。
    pub value: f32,
    /// 最小值。
    pub min: f32,
    /// 最大值。
    pub max: f32,
    /// 单位文字（如 `"MW"`、`"%"`）。
    pub unit: &'a str,
    /// 中心显示的等宽数值文本。
    pub value_text: &'a str,
    /// 起始弧度（默认左下 `135°`）。
    pub start_angle: f32,
    /// 终止弧度（默认右下 `405°`）。
    pub end_angle: f32,
    /// 弧环线宽（逻辑 px）。
    pub thickness: f32,
    /// 刻度线数量。
    pub ticks: usize,
    /// 可选阈值色段（按 `up_to` 升序排列）。
    pub thresholds: &'a [ArcThreshold],
}

impl Default for ArcGaugeSpec<'_> {
    fn default() -> Self {
        Self {
            value: 0.0,
            min: 0.0,
            max: 100.0,
            unit: "",
            value_text: "0",
            start_angle: std::f32::consts::PI * 0.75,
            end_angle: std::f32::consts::PI * 2.25,
            thickness: 6.0,
            ticks: 5,
            thresholds: &[],
        }
    }
}

/// 绘制弧形/环形矢量仪表（阈值色段、刻度线、中心等宽数值与单位，零发声）。
pub fn draw_arc_gauge(out: &mut DrawList, rect: Rect, spec: &ArcGaugeSpec<'_>) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let center = [rect.x + rect.w * 0.5, rect.y + rect.h * 0.5];
    let outer_r = (rect.w.min(rect.h) * 0.5 - 2.0).max(2.0);
    let thick = spec.thickness.clamp(1.5, outer_r * 0.45);
    let arc_r = (outer_r - thick * 0.5).max(1.0);
    let inner_r = (outer_r - thick).max(0.0);
    let sweep = spec.end_angle - spec.start_angle;

    out.sector(
        center,
        inner_r,
        outer_r,
        spec.start_angle,
        spec.end_angle,
        tokens.surface_recessed,
    );

    if !spec.thresholds.is_empty() {
        let mut from = 0.0_f32;
        for seg in spec.thresholds {
            let to = seg.up_to.clamp(from, 1.0);
            if to > from {
                out.arc(
                    center,
                    arc_r,
                    spec.start_angle + sweep * from,
                    spec.start_angle + sweep * to,
                    seg.color.with_alpha(90),
                    thick,
                );
            }
            from = to;
        }
    }

    let range = (spec.max - spec.min).max(f32::EPSILON);
    let frac = if spec.value.is_finite() {
        ((spec.value - spec.min) / range).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let active_color = spec
        .thresholds
        .iter()
        .find(|t| frac <= t.up_to)
        .map_or(tokens.accent_primary.fg, |t| t.color);
    if frac > 0.0 {
        out.arc(
            center,
            arc_r,
            spec.start_angle,
            spec.start_angle + sweep * frac,
            active_color,
            thick,
        );
    }

    if spec.ticks >= 2 {
        let tick_in = (inner_r - 3.0).max(0.0);
        for i in 0..spec.ticks {
            let ang = spec.start_angle + sweep * (i as f32 / (spec.ticks - 1) as f32);
            let (s, c) = ang.sin_cos();
            out.polyline(
                vec![
                    [center[0] + c * tick_in, center[1] + s * tick_in],
                    [center[0] + c * outer_r, center[1] + s * outer_r],
                ],
                tokens.text_secondary,
                1.0,
                false,
            );
        }
    }

    let val_size = FONT_TITLE.min((outer_r * 0.65).max(FONT_MICRO));
    out.styled_text(
        center[0],
        center[1] - val_size * 0.6,
        spec.value_text,
        val_size,
        FontStyle::MonoNumeric,
        Some((inner_r * 1.8).max(0.0)),
        tokens.text_primary,
        Align::Center,
    );
    if !spec.unit.is_empty() && outer_r >= 20.0 {
        out.styled_text(
            center[0],
            center[1] + val_size * 0.45,
            spec.unit,
            FONT_MICRO,
            FontStyle::Regular,
            Some((inner_r * 1.6).max(0.0)),
            tokens.text_secondary,
            Align::Center,
        );
    }
}
