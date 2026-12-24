//! 从 `bom_list` 拆出：`draw_row`。

use super::*;

pub(super) fn draw_row(
    out: &mut DrawList,
    reg: &ItemRegistry,
    view: Rect,
    y: f32,
    row: &FlatRow,
    ptr: (f32, f32),
) -> bool {
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    match row {
        FlatRow::Section(title) => {
            out.styled_text(
                view.x + 8.0,
                y + 4.0,
                title,
                FONT_CAPTION,
                FontStyle::Semibold,
                None,
                tokens.accent_primary.fg,
                Align::Left,
            );
            false
        }
        FlatRow::Banner(msg, color) => {
            let r = Rect::new(view.x + 6.0, y, view.w - 12.0, ROW_H);
            out.fill_rounded(r, rad, tokens.surface_elevated);
            out.styled_text(
                r.x + 8.0,
                r.y + 6.0,
                msg,
                FONT_MICRO,
                FontStyle::Regular,
                Some(r.w - 16.0),
                out.look.text(*color),
                Align::Left,
            );
            false
        }
        FlatRow::Item(key, left, right, tone) => {
            let r = Rect::new(view.x + 6.0, y, view.w - 12.0, ROW_H);
            let over = view.contains(ptr.0, ptr.1) && r.contains(ptr.0, ptr.1);
            out.fill_rounded(
                r,
                rad,
                if over {
                    tokens.surface_elevated
                } else {
                    tokens.surface_console
                },
            );
            out.frame_rounded(r, rad, tokens.border_subtle, 1.0);
            if let Some(id) = reg.id(key) {
                let col = Color::rgb(reg.get(id).color);
                out.item(Rect::new(r.x + 4.0, r.y + 3.0, 20.0, 20.0), id, col);
            }
            out.styled_text(
                r.x + 30.0,
                r.y + 6.0,
                left,
                FONT_CAPTION,
                FontStyle::Regular,
                Some((r.w - 140.0).max(40.0)),
                tokens.text_primary,
                Align::Left,
            );
            out.styled_text(
                r.right() - 8.0,
                r.y + 6.0,
                right,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                None,
                out.look.text(*tone),
                Align::Right,
            );
            over
        }
    }
}
