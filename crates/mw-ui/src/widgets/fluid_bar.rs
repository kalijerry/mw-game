//! 流体液柱槽控件：竖直/水平双布局、四分位标尺、液面高光线与等宽容量标签。
//!
//! 空槽清晰展示内凹暗底与提示文字；全部绘制函数零发声。

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::metal::grouped;
use crate::skin::Look;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};

/// 流体液柱槽排列方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FluidBarOrientation {
    /// 竖直液柱（默认，自底向上填充）。
    #[default]
    Vertical,
    /// 水平液柱（自左向右填充）。
    Horizontal,
}

/// 流体液柱槽绘制规格。
#[derive(Clone, Copy, Debug)]
pub struct FluidBarSpec<'a> {
    /// 排列方向。
    pub orientation: FluidBarOrientation,
    /// 当前液量。
    pub amount: f32,
    /// 最大容量。
    pub capacity: f32,
    /// 自定义流体主色（为 `None` 时取主题 `func_fluid.fg`）。
    pub fluid_color: Option<Color>,
    /// 容量单位（如 `"mB"`）。
    pub unit: &'a str,
    /// 空槽时显示的简短提示（为空时回退至语言包默认文案 `ui.widget.fluid.empty`）。
    pub empty_hint: &'a str,
    /// 是否绘制等宽容量文字读数。
    pub show_label: bool,
}

impl Default for FluidBarSpec<'_> {
    fn default() -> Self {
        Self {
            orientation: FluidBarOrientation::Vertical,
            amount: 0.0,
            capacity: 0.0,
            fluid_color: None,
            unit: "mB",
            empty_hint: "",
            show_label: true,
        }
    }
}

/// 格式化等宽容量标签（如 `"12,400 / 16,000 mB"`）。
pub fn format_fluid_label(amount: f32, capacity: f32, unit: &str) -> String {
    let cap = if capacity.is_finite() && capacity > 0.0 {
        capacity.round() as u64
    } else {
        0
    };
    let amt = if amount.is_finite() && amount > 0.0 {
        amount.round().min(cap as f32) as u64
    } else {
        0
    };
    if unit.is_empty() {
        format!("{} / {}", grouped(amt), grouped(cap))
    } else {
        format!("{} / {} {unit}", grouped(amt), grouped(cap))
    }
}

/// 绘制流体液柱槽（自适应暗/浅/经典外观，零发声）。
pub fn draw_fluid_bar(out: &mut DrawList, rect: Rect, spec: &FluidBarSpec<'_>) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    let tokens = out.look.tokens();
    let radius = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let cap = if spec.capacity.is_finite() && spec.capacity > 0.0 {
        spec.capacity
    } else {
        0.0
    };
    let amt = if spec.amount.is_finite() && spec.amount > 0.0 {
        spec.amount.clamp(0.0, cap)
    } else {
        0.0
    };
    let frac = if cap > 0.0 {
        (amt / cap).clamp(0.0, 1.0)
    } else {
        0.0
    };

    // E0 内凹槽底与外框。
    out.skin("bar_fluid_frame", rect, |out| {
        out.fill_rounded(rect, radius, tokens.surface_recessed);
        out.frame_rounded(rect, radius, tokens.border_default, 1.0);
    });

    let inner = rect.inset(1.0);
    if inner.w > 0.0 && inner.h > 0.0 {
        out.with_clip(inner, |out| {
            if frac > 0.0 {
                let fluid = spec.fluid_color.unwrap_or(tokens.func_fluid.fg);
                let meniscus = tokens.text_primary.with_alpha(190);
                match spec.orientation {
                    FluidBarOrientation::Vertical => {
                        let fh = (inner.h * frac).max(1.0).min(inner.h);
                        let fill_r = Rect::new(inner.x, inner.bottom() - fh, inner.w, fh);
                        out.skin("bar_fluid_fill", fill_r, |out| {
                            out.fill(fill_r, fluid);
                        });
                        out.fill(Rect::new(fill_r.x, fill_r.y, fill_r.w, 1.0), meniscus);
                    }
                    FluidBarOrientation::Horizontal => {
                        let fw = (inner.w * frac).max(1.0).min(inner.w);
                        let fill_r = Rect::new(inner.x, inner.y, fw, inner.h);
                        out.skin("bar_fluid_fill", fill_r, |out| {
                            out.fill(fill_r, fluid);
                        });
                        out.fill(
                            Rect::new(fill_r.right() - 1.0, fill_r.y, 1.0, fill_r.h),
                            meniscus,
                        );
                    }
                }
            }

            // 四分位标尺刻度线（25% / 50% / 75%）。
            let tick_color = tokens.border_highlight.with_alpha(130);
            for step in [0.25_f32, 0.5, 0.75] {
                match spec.orientation {
                    FluidBarOrientation::Vertical => {
                        let ty = inner.bottom() - inner.h * step;
                        let tw = (inner.w * 0.35).clamp(4.0, 10.0).min(inner.w);
                        out.fill(Rect::new(inner.x, ty, tw, 1.0), tick_color);
                        out.fill(Rect::new(inner.right() - tw, ty, tw, 1.0), tick_color);
                    }
                    FluidBarOrientation::Horizontal => {
                        let tx = inner.x + inner.w * step;
                        let th = (inner.h * 0.35).clamp(4.0, 10.0).min(inner.h);
                        out.fill(Rect::new(tx, inner.y, 1.0, th), tick_color);
                        out.fill(Rect::new(tx, inner.bottom() - th, 1.0, th), tick_color);
                    }
                }
            }
        });
    }

    // 等宽读数或空槽提示（内凹槽位上使用 text_primary + 微背板保证可读性）。
    if spec.show_label && rect.w >= 18.0 && rect.h >= 12.0 {
        let is_empty = amt <= 0.0 || cap <= 0.0;
        let text = if is_empty {
            if spec.empty_hint.is_empty() {
                crate::i18n::tr("ui.widget.fluid.empty")
            } else {
                spec.empty_hint.to_owned()
            }
        } else {
            format_fluid_label(amt, cap, spec.unit)
        };
        if !text.is_empty() {
            let size = if rect.h < 18.0 {
                FONT_MICRO
            } else {
                FONT_CAPTION
            };
            let plate_h = (size + 4.0).min(rect.h);
            let plate = Rect::new(
                rect.x + 2.0,
                rect.y + (rect.h - plate_h) * 0.5,
                (rect.w - 4.0).max(0.0),
                plate_h,
            );
            if !is_empty {
                out.fill(plate, tokens.surface_recessed.with_alpha(170));
            }
            out.styled_text(
                rect.x + rect.w * 0.5,
                rect.y + (rect.h - size) * 0.5,
                text,
                size,
                if is_empty {
                    FontStyle::Regular
                } else {
                    FontStyle::MonoNumeric
                },
                Some((rect.w - 6.0).max(0.0)),
                tokens.text_primary,
                Align::Center,
            );
        }
    }
}
