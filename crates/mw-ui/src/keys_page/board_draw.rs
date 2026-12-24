//! 键盘改键页底部交互式键盘热力图绘制。

use super::board::{cap_rect, caps, State};
use super::draw::center_text;
use super::layout::Geometry;
use super::{KeysPage, Tab};
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::{Radius, ThemeTokens, FONT_CAPTION};
use crate::widgets::tooltip_lines;

/// 一种键状态的底色、文字色和边框色。
fn colors(state: State, t: &ThemeTokens) -> (Color, Color, Color) {
    let of = |c: crate::tokens::SemanticColor| (c.bg, c.fg, c.border);
    match state {
        State::Free => (t.surface_recessed, t.text_secondary, t.border_subtle),
        State::Used => of(t.accent_primary),
        State::Inherited => of(t.func_logistics),
        State::Global => of(t.func_fluid),
        State::Conflict => of(t.func_danger),
        State::Fixed => (t.surface_elevated, t.text_secondary, t.border_default),
    }
}

impl KeysPage {
    /// 标题右边的颜色图例；放不下就不画。
    pub(super) fn draw_legend(&self, g: &Geometry, title: &str, out: &mut DrawList) {
        if g.board.is_none() {
            return;
        }
        let tokens = out.look.tokens();
        let items: &[(State, &str)] = match self.tab {
            Tab::All => &[(State::Used, "used"), (State::Conflict, "conflict")],
            Tab::Global => &[(State::Used, "own"), (State::Conflict, "conflict")],
            _ => &[
                (State::Used, "own"),
                (State::Inherited, "inherited"),
                (State::Global, "global"),
                (State::Conflict, "conflict"),
            ],
        };
        let width = |t: &str| crate::widgets::text_width_at(t, FONT_CAPTION);
        let mut x = g.panel.x + crate::theme::PAD + width(title) * 1.6 + 18.0;
        for (state, name) in items {
            let label = crate::i18n::tr(&format!("key.page.legend.{name}"));
            let (fill, _, edge) = colors(*state, tokens);
            if x + 14.0 + width(&label) > g.conflicts.x - 4.0 {
                return;
            }
            let swatch = Rect::new(x, g.panel.y + 11.0, 10.0, 10.0);
            out.fill(swatch, fill);
            out.frame_rounded(swatch, Radius::R0.corners(), edge, 1.0);
            out.styled_text(
                x + 14.0,
                g.panel.y + 10.0,
                label.clone(),
                FONT_CAPTION,
                FontStyle::Regular,
                None,
                tokens.text_secondary,
                Align::Left,
            );
            x += 24.0 + width(&label);
        }
    }

    pub(super) fn draw_board(
        &self,
        g: &Geometry,
        size: (f32, f32),
        pointer: (f32, f32),
        s: &Settings,
        out: &mut DrawList,
    ) {
        let Some((area, unit)) = g.board else {
            return;
        };
        let tokens = out.look.tokens();
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        let mut tip = None;
        for c in caps() {
            let r = cap_rect(area, unit, c);
            let (state, names) = self.key_state(s, c.3);
            let (fill, fg, edge) = colors(state, tokens);
            out.fill_rounded(r, rad, fill);
            let over = r.contains(pointer.0, pointer.1);
            let marked = over || self.key_filter == Some(c.3);
            let border = if marked { tokens.border_focus } else { edge };
            out.frame_rounded(r, rad, border, if marked { 1.5 } else { 1.0 });
            center_text(out, r, c.4, FontStyle::MonoNumeric, fg);
            if over && !names.is_empty() {
                tip = Some(names);
            }
        }
        if let Some(names) = tip {
            let lines: Vec<&str> = names.iter().map(String::as_str).collect();
            tooltip_lines(out, &lines, pointer.0, pointer.1, size);
        }
    }
}
