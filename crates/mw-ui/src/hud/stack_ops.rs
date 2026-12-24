//! 从 `hud` 拆出：`stack`、`shadowed`、`xp_groove`。

use super::*;

pub(super) fn stack(
    out: &mut DrawList,
    tokens: &ThemeTokens,
    reg: &ItemRegistry,
    r: Rect,
    s: ItemStack,
) {
    out.item(
        r.inset(2.0 * ART),
        s.item,
        Color::rgb(reg.get(s.item).color),
    );
    durability_bar(out, reg, r.inset(ART), s);
    if s.count > 1 {
        shadowed(
            out,
            tokens,
            (r.right() - 1.5 * ART, r.bottom() - 15.0),
            &s.count.to_string(),
            FONT_CAPTION + 1.0,
            FontStyle::MonoNumeric,
            Align::Right,
            1.0,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn shadowed(
    out: &mut DrawList,
    tokens: &ThemeTokens,
    at: (f32, f32),
    text: &str,
    size: f32,
    style: FontStyle,
    align: Align,
    alpha: f32,
) {
    let a = (alpha * 255.0).round() as u8;
    let shadow_c = tokens
        .border_default
        .with_alpha((alpha * 210.0).round() as u8);
    out.styled_text(
        at.0 + 1.0,
        at.1 + 1.0,
        text,
        size,
        style,
        None,
        shadow_c,
        align,
    );
    out.styled_text(
        at.0,
        at.1,
        text,
        size,
        style,
        None,
        tokens.text_primary.with_alpha(a),
        align,
    );
}

pub(super) fn xp_groove(
    out: &mut DrawList,
    tokens: &ThemeTokens,
    classic: bool,
    r: Rect,
    ratio: f32,
) {
    let radius = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    out.skin("bar_xp_bg", r, |out| {
        out.fill_rounded(r, radius, tokens.surface_recessed);
        out.frame_rounded(r, radius, tokens.border_default, 1.0);
    });
    let inner = r.inset(1.5);
    let filled_w = (inner.w * ratio.clamp(0.0, 1.0)).floor();
    if filled_w > 0.0 {
        let fill_r = Rect::new(inner.x, inner.y, filled_w, inner.h);
        out.skin("bar_xp_fill", fill_r, |out| {
            out.fill_rounded(fill_r, radius, tokens.func_logistics.fg);
        });
    }
    for i in 1..XP_SEGMENTS {
        let x = (inner.w * i as f32 / XP_SEGMENTS as f32).round();
        out.fill(
            Rect::new(inner.x + x, inner.y, 1.0, inner.h),
            tokens.border_default.with_alpha(150),
        );
    }
}
