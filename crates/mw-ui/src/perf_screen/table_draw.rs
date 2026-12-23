//! 性能测试页 Done 态等宽结果表（斑马纹分隔与三档帧率语义色标）绘制。

use super::{PerfRow, LINE};
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::theme::PAD;
use crate::tokens::{ThemeTokens, FONT_CAPTION};

/// 解析帧率数字并映射为三档语义色（≥60 物流绿 / 30..60 电力琥珀 / <30 告警红）。
fn fps_tier_color(val: &str, tokens: &ThemeTokens) -> Color {
    let num: String = val
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if let Ok(fps) = num.parse::<f32>() {
        if fps >= 60.0 {
            return tokens.func_logistics.fg;
        }
        if fps >= 30.0 {
            return tokens.func_power.fg;
        }
        return tokens.func_danger.fg;
    }
    tokens.text_primary
}

/// 在 `p` 内从 `y` 处开始绘制性能测试结果摘要与帧率分档表格。
pub(super) fn draw_done_table(
    out: &mut DrawList,
    p: Rect,
    mut y: f32,
    adapter: &str,
    columns: &[String],
    rows: &[PerfRow],
) {
    let tokens = out.look.tokens();
    out.styled_text(
        p.x + PAD,
        y,
        adapter,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(p.w - 2.0 * PAD),
        tokens.text_primary,
        Align::Left,
    );
    y += LINE;
    out.styled_text(
        p.x + PAD,
        y,
        crate::i18n::tr("ui.perf.note"),
        FONT_CAPTION,
        FontStyle::Regular,
        Some(p.w - 2.0 * PAD),
        tokens.text_secondary,
        Align::Left,
    );
    y += LINE + 2.0;

    let name_w = (p.w - 2.0 * PAD) * 0.4;
    let col_w = (p.w - 2.0 * PAD - name_w) / columns.len().max(1) as f32;
    let right = |i: usize| p.x + PAD + name_w + (i + 1) as f32 * col_w;
    for (i, head) in columns.iter().enumerate() {
        out.styled_text(
            right(i),
            y,
            head,
            FONT_CAPTION,
            FontStyle::Semibold,
            None,
            tokens.accent_primary.fg,
            Align::Right,
        );
    }
    y += LINE;
    out.fill(
        Rect::new(p.x + PAD, y - 2.0, p.w - 2.0 * PAD, 1.0),
        tokens.border_subtle,
    );
    for (ri, row) in rows.iter().enumerate() {
        if ri % 2 == 1 {
            out.fill(
                Rect::new(p.x + PAD - 2.0, y - 1.0, p.w - 2.0 * PAD + 4.0, LINE),
                tokens.surface_recessed.with_alpha(130),
            );
        }
        out.styled_text(
            p.x + PAD,
            y,
            &row.label,
            FONT_CAPTION,
            FontStyle::Regular,
            Some(name_w - 6.0),
            tokens.text_primary,
            Align::Left,
        );
        for (i, v) in row.values.iter().enumerate() {
            let c = fps_tier_color(v, tokens);
            out.styled_text(
                right(i),
                y,
                v,
                FONT_CAPTION,
                FontStyle::MonoNumeric,
                None,
                c,
                Align::Right,
            );
        }
        y += LINE;
    }
}
