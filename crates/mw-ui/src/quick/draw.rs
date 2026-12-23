//! 弹出页 8 扇区径向轮盘绘制（列表/搜索模式见 `draw_list`）。

use super::{Mode, QuickScreen, WHEEL_PAGES, WHEEL_SLOTS};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::tokens::{FONT_CAPTION, FONT_MICRO};

/// 指针离中心不到这个距离时不选任何格。
const DEADZONE: f32 = 26.0;

impl QuickScreen {
    fn center(&self) -> (f32, f32) {
        ((self.size.0 / 2.0).floor(), (self.size.1 / 2.0).floor())
    }

    fn wheel_radii(&self) -> (f32, f32) {
        let min_side = self.size.0.min(self.size.1);
        let outer = (min_side * 0.36).clamp(92.0, 146.0);
        let inner = (outer * 0.38).clamp(38.0, 56.0);
        (inner, outer)
    }

    /// 指针方向上的扇区编号（0 为正上方，顺时针 0..8）；落入中心死区返回 `None`。
    pub(super) fn wheel_at(&self) -> Option<usize> {
        let (x, y) = self.pointer?;
        let (cx, cy) = self.center();
        let (dx, dy) = (x - cx, y - cy);
        if dx.hypot(dy) < DEADZONE {
            return None;
        }
        let turn = dx.atan2(-dy) / std::f32::consts::TAU;
        let i = (turn * WHEEL_SLOTS as f32).round() as i32;
        Some(i.rem_euclid(WHEEL_SLOTS as i32) as usize)
    }

    /// 画整页（零发声）。
    pub fn draw(&self, out: &mut DrawList) {
        if self.mode == Mode::Wheel {
            self.draw_wheel(out);
        } else {
            self.draw_list(out);
        }
    }

    fn draw_wheel(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let (cx, cy) = self.center();
        let (inner_r, outer_r) = self.wheel_radii();
        let hover = self.wheel_at();
        let step = std::f32::consts::TAU / WHEEL_SLOTS as f32;
        let gap = 0.035_f32;

        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim.with_alpha(150),
        );

        for i in 0..WHEEL_SLOTS {
            let mid = -std::f32::consts::FRAC_PI_2 + i as f32 * step;
            let a0 = mid - step * 0.5 + gap;
            let a1 = mid + step * 0.5 - gap;
            let active = hover == Some(i);
            let r_out = if active { outer_r + 6.0 } else { outer_r };
            let slot_idx = self.page * WHEEL_SLOTS + i;
            let entry = self.slot_entry(slot_idx);
            let fill = if active {
                tokens.accent_primary.bg.with_alpha(232)
            } else if entry.is_some() {
                tokens.surface_base.with_alpha(228)
            } else {
                tokens.surface_recessed.with_alpha(190)
            };
            out.sector([cx, cy], inner_r + 2.0, r_out, a0, a1, fill);
            out.arc(
                [cx, cy],
                r_out,
                a0,
                a1,
                if active {
                    tokens.accent_primary.fg
                } else {
                    tokens.border_default
                },
                if active { 2.0 } else { 1.0 },
            );

            let label_r = (inner_r + r_out) * 0.53;
            let lx = cx + mid.cos() * label_r;
            let ly = cy + mid.sin() * label_r - FONT_CAPTION * 0.55;
            let (label, fg) = match entry {
                Some(e) => (
                    e.label.clone(),
                    if active {
                        tokens.text_primary
                    } else {
                        tokens.text_primary.with_alpha(230)
                    },
                ),
                None => (crate::i18n::tr("key.wheel.empty"), tokens.text_disabled),
            };
            out.styled_text(
                lx,
                ly,
                label,
                FONT_CAPTION,
                if active {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some((outer_r * 0.62).max(52.0)),
                fg,
                Align::Center,
            );
        }

        out.sector(
            [cx, cy],
            0.0,
            inner_r,
            0.0,
            std::f32::consts::TAU,
            tokens.surface_elevated.with_alpha(238),
        );
        out.arc(
            [cx, cy],
            inner_r,
            0.0,
            std::f32::consts::TAU,
            if hover.is_some() {
                tokens.accent_primary.fg
            } else {
                tokens.border_default
            },
            1.5,
        );

        if let Some((px, py)) = self.pointer {
            let (dx, dy) = (px - cx, py - cy);
            let dist = dx.hypot(dy);
            if dist >= DEADZONE {
                let ux = dx / dist;
                let uy = dy / dist;
                let tip = dist.min(inner_r + 14.0);
                out.polyline(
                    vec![
                        [cx + ux * (inner_r * 0.55), cy + uy * (inner_r * 0.55)],
                        [cx + ux * tip, cy + uy * tip],
                    ],
                    tokens.accent_primary.fg,
                    2.0,
                    false,
                );
            }
        }

        let active_name = hover
            .and_then(|i| self.slot_entry(self.page * WHEEL_SLOTS + i))
            .map(|e| e.label.clone())
            .unwrap_or_else(|| self.title.clone());
        out.styled_text(
            cx,
            cy - 18.0,
            active_name,
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(inner_r * 1.8),
            tokens.text_primary,
            Align::Center,
        );
        let page = format!("{} / {}", self.page + 1, WHEEL_PAGES);
        out.styled_text(
            cx,
            cy - 2.0,
            page,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(inner_r * 1.6),
            tokens.accent_primary.fg,
            Align::Center,
        );
        out.styled_text(
            cx,
            cy + outer_r + 12.0,
            crate::i18n::tr("key.wheel.help"),
            FONT_MICRO,
            FontStyle::Regular,
            Some((self.size.0 - 24.0).max(120.0)),
            tokens.text_secondary,
            Align::Center,
        );
    }
}
