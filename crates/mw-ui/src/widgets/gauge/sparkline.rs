//! 迷你折线图（火花线）控件：多序列、微网格参考线与最大/最小/当前等宽读数。

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};

/// 迷你折线图单条数据序列。
#[derive(Clone, Copy, Debug)]
pub struct SparkSeries<'a> {
    /// 采样点切片。
    pub samples: &'a [f32],
    /// 折线颜色。
    pub color: Color,
}

/// 绘制迷你折线图 / 火花线（多序列、微网格底线、最大/最小/当前等宽读数，零发声）。
pub fn draw_sparkline(
    out: &mut DrawList,
    rect: Rect,
    series: &[SparkSeries<'_>],
    unit: &str,
    show_stats: bool,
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
    out.fill_rounded(rect, radius, tokens.surface_recessed);
    out.frame_rounded(rect, radius, tokens.border_default, 1.0);

    let header_h = if show_stats && rect.h >= 28.0 {
        14.0
    } else {
        0.0
    };
    let plot = Rect::new(
        rect.x + 4.0,
        rect.y + header_h + 3.0,
        (rect.w - 8.0).max(0.0),
        (rect.h - header_h - 6.0).max(0.0),
    );
    if plot.w <= 0.0 || plot.h <= 0.0 {
        return;
    }

    // 微网格水平参考线。
    for t in [0.25_f32, 0.5, 0.75] {
        let y = plot.y + plot.h * t;
        out.polyline(
            vec![[plot.x, y], [plot.right(), y]],
            tokens.border_subtle.with_alpha(120),
            1.0,
            false,
        );
    }

    let (mut min_v, mut max_v, mut last_v) = (f32::INFINITY, f32::NEG_INFINITY, 0.0_f32);
    let mut has_sample = false;
    for s in series {
        for &v in s.samples {
            if v.is_finite() {
                min_v = min_v.min(v);
                max_v = max_v.max(v);
                last_v = v;
                has_sample = true;
            }
        }
    }
    if !has_sample {
        return;
    }
    let span = (max_v - min_v).max(1e-4);

    out.with_clip(plot, |out| {
        for s in series {
            let finite: Vec<f32> = s
                .samples
                .iter()
                .copied()
                .filter(|v| v.is_finite())
                .collect();
            if finite.len() < 2 {
                continue;
            }
            let denom = (finite.len() - 1) as f32;
            let pts: Vec<[f32; 2]> = finite
                .iter()
                .enumerate()
                .map(|(i, &v)| {
                    let x = plot.x + plot.w * (i as f32 / denom);
                    let norm = ((v - min_v) / span).clamp(0.0, 1.0);
                    let y = plot.bottom() - plot.h * norm;
                    [x, y]
                })
                .collect();
            out.polyline(pts, s.color, 1.5, false);
        }
    });

    if header_h > 0.0 {
        let stat = format!("↑{max_v:.0} ↓{min_v:.0} •{last_v:.0}{unit}");
        out.styled_text(
            rect.right() - 4.0,
            rect.y + 2.0,
            stat,
            FONT_MICRO.min(FONT_CAPTION),
            FontStyle::MonoNumeric,
            Some((rect.w - 8.0).max(0.0)),
            tokens.text_primary,
            Align::Right,
        );
    }
}
