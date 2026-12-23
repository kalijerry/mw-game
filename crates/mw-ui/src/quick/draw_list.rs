//! 快捷弹出页列表模式绘制：动作搜索命令面板与数字键帽交互菜单（带 `with_clip` 裁切）。

use super::{Mode, QuickScreen, LIST_ROWS};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::FallbackMeasure;
use crate::skin::Look;
use crate::theme::PAD;
use crate::tokens::{Breakpoint, Elevation, Radius, FONT_BODY, FONT_H2, FONT_MICRO};
use crate::widgets::{draw_keycap, panel, search_field};

const LIST_W: f32 = 340.0;
const ROW: f32 = 24.0;

impl QuickScreen {
    fn list_panel(&self) -> Rect {
        let rows = if self.mode == Mode::Menu {
            self.entries.len().clamp(1, LIST_ROWS)
        } else {
            LIST_ROWS
        };
        let top = if self.typing() { 58.0 } else { 30.0 };
        let h = top + rows as f32 * ROW + 10.0;
        let w = LIST_W.min((self.size.0 - 12.0).max(180.0));
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        )
    }

    /// 列表可见的第一项序号与各可见行的矩形。
    pub(super) fn list_rows(&self) -> (usize, Vec<Rect>) {
        let p = self.list_panel();
        let total = self.matches().len();
        let start = self.cursor.saturating_sub(LIST_ROWS - 1);
        let top = if self.typing() { 58.0 } else { 30.0 };
        let rects = (0..total.saturating_sub(start).min(LIST_ROWS))
            .map(|i| {
                Rect::new(
                    p.x + PAD,
                    p.y + top + i as f32 * ROW,
                    p.w - 2.0 * PAD,
                    ROW - 2.0,
                )
            })
            .collect();
        (start, rects)
    }

    pub(super) fn draw_list(&self, out: &mut DrawList) {
        let tokens = out.look.tokens();
        let classic = out.look == Look::Classic;
        let p = self.list_panel();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.bg_scrim.with_alpha(150),
        );
        if classic {
            panel(out, p, &self.title);
        } else {
            let rad = Radius::R3.corners();
            if let Some(sh) = Elevation::E3.shadow(rad) {
                out.shadow(p, sh);
            }
            out.fill_rounded(p, rad, tokens.surface_base.with_alpha(242));
            out.highlight_edge(p, rad, tokens.border_highlight);
            out.frame_rounded(p, rad, tokens.border_default, 1.5);
            out.styled_text(
                p.x + PAD,
                p.y + 7.0,
                &self.title,
                FONT_H2 - 2.0,
                FontStyle::Semibold,
                Some((p.w - 2.0 * PAD).max(60.0)),
                tokens.accent_primary.fg,
                Align::Left,
            );
        }
        if self.typing() {
            let field = Rect::new(p.x + PAD, p.y + 30.0, p.w - 2.0 * PAD, 22.0);
            let hover = self.pointer.is_some_and(|(x, y)| field.contains(x, y));
            let bp = Breakpoint::from_size(self.size.0, self.size.1);
            search_field(
                out,
                field,
                &self.query,
                &crate::i18n::tr("ui.recipe.search_hint"),
                true,
                hover,
                &FallbackMeasure,
                bp,
            );
        }
        let found = self.matches();
        let list_y = p.y + if self.typing() { 56.0 } else { 28.0 };
        let list_clip = Rect::new(
            p.x + PAD - 1.0,
            list_y,
            (p.w - 2.0 * PAD + 2.0).max(0.0),
            (p.bottom() - list_y - 4.0).max(0.0),
        );
        let measure = FallbackMeasure;
        out.with_clip(list_clip, |out| {
            if found.is_empty() {
                out.styled_text(
                    p.x + p.w * 0.5,
                    list_clip.y + 16.0,
                    crate::i18n::tr("key.page.empty"),
                    FONT_BODY,
                    FontStyle::Regular,
                    Some(list_clip.w - 8.0),
                    tokens.text_secondary,
                    Align::Center,
                );
                return;
            }
            let (start, rects) = self.list_rows();
            for (line, r) in rects.into_iter().enumerate() {
                let e = found[start + line];
                let selected = start + line == self.cursor;
                let row_rad = if classic {
                    Radius::R0.corners()
                } else {
                    Radius::R1.corners()
                };
                if selected {
                    out.fill_rounded(r, row_rad, tokens.accent_primary.bg);
                    out.frame_rounded(r, row_rad, tokens.accent_primary.fg, 1.0);
                }
                let mut text_x = r.x + 6.0;
                if self.mode == Mode::Menu {
                    let num = (start + line + 1).to_string();
                    let cap = draw_keycap(out, text_x, r.y + 2.0, &num, &measure);
                    text_x = cap.right() + 6.0;
                }
                let hint_w = if e.hint.is_empty() { 0.0 } else { 54.0 };
                out.styled_text(
                    text_x,
                    r.y + 4.0,
                    e.label.clone(),
                    FONT_BODY,
                    if selected {
                        FontStyle::Semibold
                    } else {
                        FontStyle::Regular
                    },
                    Some((r.right() - text_x - hint_w - 6.0).max(40.0)),
                    tokens.text_primary,
                    Align::Left,
                );
                if !e.hint.is_empty() {
                    let kw = (crate::widgets::text_width_at(&e.hint, FONT_MICRO) + 10.0)
                        .clamp(18.0, 56.0);
                    draw_keycap(out, r.right() - kw - 4.0, r.y + 2.0, &e.hint, &measure);
                }
            }
        });
    }
}
