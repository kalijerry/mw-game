//! 储罐连柱页的拟真竖直液柱视窗绘制：左侧玻璃管拼接液柱、右侧逐层读数卡与底部合计条。

use super::{TankScreen, BAR_H, COL_W, ROW_H};
use crate::console_frame::{
    draw_console_button, draw_console_card, draw_console_panel, draw_console_scrim,
};
use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Radius, FONT_CAPTION, FONT_MICRO};
use crate::widgets::ButtonVariant;

impl TankScreen {
    /// 绘制左侧整根储罐连柱玻璃管：按层自底向上拼接液面，并高亮玩家注视层。
    fn draw_column(&self, out: &mut DrawList, col: Rect) {
        let tokens = out.look.tokens();
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        out.skin("bar_fluid_frame", col, |out| {
            out.fill(col, tokens.surface_recessed);
            out.frame_rounded(col, rad, tokens.border_default, 1.0);
        });
        let inner = col.inset(2.0);
        let n = self.rows.len().max(1);
        let layer_h = inner.h / n as f32;
        if inner.w > 0.0 && inner.h > 0.0 {
            out.with_clip(inner, |out| {
                for (i, row) in self.rows.iter().enumerate() {
                    let ly = inner.y + i as f32 * layer_h;
                    let fill = row.fill.clamp(0.0, 1.0);
                    if fill > 0.0 {
                        let fh = (layer_h * fill).max(2.0).min(layer_h);
                        let fy = ly + layer_h - fh;
                        let liquid = if row.color == Color::rgb(0) {
                            tokens.func_fluid.fg
                        } else {
                            row.color
                        };
                        let fill_r = Rect::new(inner.x, fy, inner.w, fh);
                        out.skin("bar_fluid_fill", fill_r, |out| {
                            out.fill(fill_r, liquid);
                            out.fill(
                                Rect::new(inner.x, fy, inner.w, 1.0),
                                tokens.text_primary.with_alpha(190),
                            );
                        });
                    }
                    if i > 0 {
                        out.fill(
                            Rect::new(inner.x, ly, inner.w, 1.0),
                            tokens.border_subtle.with_alpha(170),
                        );
                    }
                    if row.marked {
                        out.frame(
                            Rect::new(inner.x, ly, inner.w, layer_h),
                            tokens.border_focus,
                            1.5,
                        );
                    }
                }
                // 玻璃管四分位标尺刻度。
                let tick = tokens.border_highlight.with_alpha(140);
                for step in [0.25_f32, 0.5, 0.75] {
                    let ty = inner.bottom() - inner.h * step;
                    out.fill(Rect::new(inner.x, ty, 8.0, 1.0), tick);
                    out.fill(Rect::new(inner.right() - 8.0, ty, 8.0, 1.0), tick);
                }
            });
        }
    }

    /// 底部合计液柱条：按每层液体颜色自左向右拼接。
    fn draw_total(&self, out: &mut DrawList, y: f32) {
        let tokens = out.look.tokens();
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let bar = Rect::new(self.rect.x + PAD, y, self.rect.w - 2.0 * PAD, BAR_H);
        out.skin("bar_fluid_frame", bar, |out| {
            out.fill(bar, tokens.surface_recessed);
            out.frame_rounded(bar, rad, tokens.border_default, 1.0);
        });
        let share = bar.w / self.rows.len().max(1) as f32;
        let mut x = bar.x;
        for row in self.rows.iter().rev() {
            let w = share * row.fill.clamp(0.0, 1.0);
            if w > 0.0 {
                let liquid = if row.color == Color::rgb(0) {
                    tokens.func_fluid.fg
                } else {
                    row.color
                };
                out.fill(Rect::new(x, bar.y + 1.0, w, (bar.h - 2.0).max(1.0)), liquid);
                x += w;
            }
        }
    }

    pub fn draw(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        draw_console_scrim(out, self.size);
        draw_console_panel(out, self.rect, &self.title, Some(tokens.func_fluid.fg));

        let body_top = self.rect.y + 32.0;
        let list_h = (self.rows.len().max(1) as f32 * ROW_H).max(96.0);
        let col_rect = Rect::new(self.rect.x + PAD, body_top, COL_W, list_h - 4.0);
        self.draw_column(out, col_rect);

        let rx = col_rect.right() + 10.0;
        let rw = (self.rect.right() - PAD - rx).max(80.0);
        for (i, row) in self.rows.iter().enumerate() {
            let y = body_top + i as f32 * ROW_H;
            let cell = Rect::new(rx, y, rw, ROW_H - 4.0);
            draw_console_card(out, cell, row.marked.then_some(tokens.border_focus));

            let fill = row.fill.clamp(0.0, 1.0);
            let swatch_c = if fill <= 0.0 || row.color == Color::rgb(0) {
                tokens.text_disabled
            } else {
                row.color
            };
            out.fill(Rect::new(cell.x + 6.0, cell.y + 6.0, 8.0, 8.0), swatch_c);
            out.styled_text(
                cell.x + 18.0,
                cell.y + 4.0,
                &row.label,
                FONT_CAPTION,
                if row.marked {
                    FontStyle::Semibold
                } else {
                    FontStyle::Regular
                },
                Some((cell.w - 58.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
            let pct = format!("{}%", (fill * 100.0).round() as u32);
            out.styled_text(
                cell.right() - 6.0,
                cell.y + 4.0,
                pct,
                FONT_MICRO,
                FontStyle::MonoNumeric,
                None,
                if row.marked {
                    tokens.func_fluid.fg
                } else {
                    tokens.text_secondary
                },
                Align::Right,
            );

            let bar = Rect::new(cell.x + 6.0, cell.bottom() - 9.0, cell.w - 12.0, 5.0);
            out.fill(bar, tokens.surface_base);
            if fill > 0.0 {
                out.fill(Rect::new(bar.x, bar.y, bar.w * fill, bar.h), swatch_c);
            }
            out.frame(bar, tokens.border_subtle, 1.0);
        }

        let total_y = body_top + list_h + 4.0;
        out.icon(
            Rect::new(self.rect.x + PAD, total_y, 12.0, 12.0),
            IconKind::Fluid,
            tokens.func_fluid.fg,
        );
        out.styled_text(
            self.rect.x + PAD + 16.0,
            total_y,
            &self.total,
            FONT_CAPTION,
            FontStyle::MonoNumeric,
            Some((self.rect.w - 2.0 * PAD - 16.0).max(40.0)),
            tokens.text_primary,
            Align::Left,
        );
        self.draw_total(out, total_y + 16.0);
        let close = self.close_button();
        draw_console_button(
            out,
            close,
            &crate::i18n::tr("ui.label.close"),
            ButtonVariant::Secondary,
            Some(IconKind::Close),
            close.contains(self.pointer.0, self.pointer.1),
            true,
        );
    }
}
