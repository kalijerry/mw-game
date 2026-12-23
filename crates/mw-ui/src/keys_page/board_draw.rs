//! 键盘改键页底部交互式键盘热力图绘制。

use super::board::{cap_rect, caps, State};
use super::draw::center_text;
use super::layout::Geometry;
use super::KeysPage;
use crate::draw::{DrawList, FontStyle};
use crate::settings::Settings;
use crate::skin::Look;
use crate::tokens::Radius;
use crate::widgets::tooltip_lines;

impl KeysPage {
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
            let (fill, fg) = match state {
                State::Free => (tokens.surface_recessed, tokens.text_secondary),
                State::Used => (tokens.accent_primary.bg, tokens.accent_primary.fg),
                State::Conflict => (tokens.func_danger.bg, tokens.func_danger.fg),
                State::Fixed => (tokens.surface_elevated, tokens.text_primary),
            };
            out.fill_rounded(r, rad, fill);
            let over = r.contains(pointer.0, pointer.1);
            let marked = over || self.key_filter == Some(c.3);
            let border = if marked {
                tokens.border_focus
            } else if state == State::Conflict {
                tokens.func_danger.border
            } else if state == State::Used {
                tokens.accent_primary.border
            } else {
                tokens.border_subtle
            };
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
