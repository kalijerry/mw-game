//! 底座四幕主线 HUD 绘制：幕数进度卡、界核守卫首领血条与 4 枚护盾晶柱槽位。

mod compass;

use super::{act_hint_key, act_title_key, MainlineHudView};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_TITLE};

const CARD_PAD_X: f32 = 8.0;
const CARD_PAD_Y: f32 = 6.0;
const CRYSTAL_TOTAL: u8 = 4;

fn wrap_lines(text: &str, max_w: f32, style: FontStyle, size: f32) -> Vec<String> {
    let measure = FallbackMeasure;
    let budget = max_w.max(24.0);
    let mut lines = Vec::new();
    let mut cur = String::new();
    let mut used = 0.0;
    let mut buf = [0u8; 4];
    for ch in text.chars() {
        let cw = measure.width(ch.encode_utf8(&mut buf), style, size);
        if used + cw > budget && !cur.is_empty() {
            let cut = match cur.rfind(' ') {
                Some(i) if ch.is_ascii() && ch != ' ' && i > 0 => i + 1,
                _ => cur.len(),
            };
            let tail = cur.split_off(cut);
            used = measure.width(&tail, style, size);
            lines.push(std::mem::replace(&mut cur, tail));
        }
        cur.push(ch);
        used += cw;
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// 在左上角 `(x, y)` 绘制纯底座四幕主线进度卡片，返回实际占用逻辑矩形。
pub fn draw_act_card(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    view: &MainlineHudView,
) -> Option<Rect> {
    if max_w < 96.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let act = view.act_clamped();
    let measure = FallbackMeasure;
    let inner_w = (max_w - CARD_PAD_X * 2.0 - 4.0).max(64.0);

    let act_num = act.to_string();
    let header = crate::i18n::tr_args("ui.mainline.act_header", &[("n", &act_num)]);
    let title = crate::i18n::tr(act_title_key(act));
    let mut body_lines = wrap_lines(
        &crate::i18n::tr(act_hint_key(act)),
        inner_w,
        FontStyle::Regular,
        FONT_BODY,
    );
    let sanctum_row = (!view.sanctum_hint.is_empty())
        .then(|| compass::measure_sanctum_row(&view.sanctum_hint, inner_w));
    if view.pedestals_lit > 0 || act == 3 {
        let lit = view.pedestals_lit.min(CRYSTAL_TOTAL).to_string();
        body_lines.push(crate::i18n::tr_args(
            "ui.mainline.pedestals",
            &[("lit", &lit)],
        ));
    }
    if view.victory {
        body_lines.push(crate::i18n::tr("ui.mainline.cleared_badge"));
    }

    let title_h = measure.line_height(FontStyle::Semibold, FONT_TITLE);
    let body_h = measure.line_height(FontStyle::Regular, FONT_BODY);
    let cap_h = measure.line_height(FontStyle::Semibold, FONT_CAPTION);
    let sanctum_h = sanctum_row.as_ref().map_or(0.0, |r| r.4 + 2.0);
    let card_h = CARD_PAD_Y * 2.0
        + cap_h
        + 2.0
        + title_h
        + 3.0
        + sanctum_h
        + body_h * body_lines.len() as f32;
    let mut widest = measure.width(&header, FontStyle::Semibold, FONT_CAPTION);
    widest = widest.max(measure.width(&title, FontStyle::Semibold, FONT_TITLE));
    if let Some(r) = &sanctum_row {
        widest = widest.max(r.3);
    }
    for line in &body_lines {
        widest = widest.max(measure.width(line, FontStyle::Regular, FONT_BODY));
    }
    let card_w = (widest + CARD_PAD_X * 2.0 + 4.0).clamp(140.0, max_w);
    let rect = Rect::new(origin.0, origin.1, card_w, card_h);

    let accent = if view.victory {
        tokens.func_logistics.fg
    } else {
        tokens.accent_primary.fg
    };
    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_hud);
        if !classic {
            out.highlight_edge(rect, r, tokens.border_highlight);
        }
        out.frame_rounded(rect, r, tokens.border_default, 1.0);
    });
    out.fill(Rect::new(rect.x, rect.y, 2.5, rect.h), accent);

    let tx = rect.x + CARD_PAD_X + 2.0;
    let mut ty = rect.y + CARD_PAD_Y;
    out.styled_text(
        tx,
        ty,
        header,
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(inner_w),
        accent,
        Align::Left,
    );
    ty += cap_h + 2.0;
    out.styled_text(
        tx,
        ty,
        title,
        FONT_TITLE,
        FontStyle::Semibold,
        Some(inner_w),
        tokens.text_primary,
        Align::Left,
    );
    ty += title_h + 3.0;
    if sanctum_row.is_some() {
        ty += compass::draw_sanctum_row(out, tx, ty, inner_w, &view.sanctum_hint) + 2.0;
    }
    for line in &body_lines {
        out.styled_text(
            tx,
            ty,
            line.clone(),
            FONT_BODY,
            FontStyle::Regular,
            Some(inner_w),
            tokens.text_secondary,
            Align::Left,
        );
        ty += body_h;
    }
    let val = format!("{act}/4");
    crate::draw::hint_label_id(out, "mainline_act", rect, &act_num, Some(&val));
    Some(rect)
}

/// 在顶部居中位置绘制界核守卫首领血条与 4 枚护盾晶柱槽位，返回实际占用矩形。
pub fn draw_boss_bar(
    out: &mut DrawList,
    center_x: f32,
    top_y: f32,
    max_w: f32,
    view: &MainlineHudView,
) -> Option<Rect> {
    if !view.boss_active || max_w < 160.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let pip_r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };

    let w = max_w.clamp(160.0, 340.0);
    let h = 48.0;
    let rect = Rect::new((center_x - w * 0.5).floor(), top_y, w, h);
    let shielded = view.boss_shielded();
    let bar_accent = if shielded {
        tokens.func_fluid.fg
    } else {
        tokens.func_danger.fg
    };

    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_hud);
        if !classic {
            out.highlight_edge(rect, r, tokens.border_highlight);
        }
        out.frame_rounded(rect, r, tokens.border_default, 1.0);
    });
    out.fill(Rect::new(rect.x, rect.y, 2.5, rect.h), bar_accent);

    let name = crate::i18n::tr("ui.mainline.boss_name");
    let hp_text = crate::i18n::tr_args(
        "ui.mainline.boss_hp",
        &[
            ("hp", &view.boss_hp.to_string()),
            ("max", &view.boss_max_hp.to_string()),
        ],
    );
    out.styled_text(
        rect.x + 10.0,
        rect.y + 5.0,
        name.clone(),
        FONT_TITLE,
        FontStyle::Semibold,
        Some((rect.w * 0.55).max(60.0)),
        tokens.text_primary,
        Align::Left,
    );
    out.styled_text(
        rect.right() - 10.0,
        rect.y + 6.0,
        hp_text.clone(),
        FONT_BODY,
        FontStyle::MonoNumeric,
        Some((rect.w * 0.4).max(48.0)),
        tokens.text_secondary,
        Align::Right,
    );

    let ratio = if view.boss_max_hp > 0 {
        (view.boss_hp as f32 / view.boss_max_hp as f32).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let bar = Rect::new(rect.x + 10.0, rect.y + 24.0, rect.w - 20.0, 7.0);
    out.fill_rounded(bar, pip_r, tokens.surface_recessed);
    if ratio > 0.0 {
        let fill = Rect::new(bar.x + 1.0, bar.y + 1.0, (bar.w - 2.0) * ratio, bar.h - 2.0);
        out.fill_rounded(fill, pip_r, bar_accent);
    }
    out.frame_rounded(bar, pip_r, tokens.border_subtle, 1.0);

    let alive = view.crystals_alive.min(CRYSTAL_TOTAL);
    let crystal_label = if shielded {
        crate::i18n::tr_args(
            "ui.mainline.crystals_shielded",
            &[("alive", &alive.to_string())],
        )
    } else {
        crate::i18n::tr("ui.mainline.crystals_broken")
    };
    let pip_y = rect.y + 36.0;
    let mut px = rect.x + 10.0;
    let pip_w = 10.0;
    let pip_h = 6.0;
    let crystals_rect = Rect::new(px, pip_y - 1.0, rect.w - 20.0, 10.0);
    for i in 0..CRYSTAL_TOTAL {
        let slot = Rect::new(px, pip_y, pip_w, pip_h);
        if i < alive {
            out.fill_rounded(slot, pip_r, tokens.func_fluid.fg);
            out.frame_rounded(slot, pip_r, tokens.func_fluid.border, 1.0);
        } else {
            out.fill_rounded(slot, pip_r, tokens.surface_recessed);
            out.frame_rounded(slot, pip_r, tokens.border_subtle, 1.0);
        }
        px += pip_w + 4.0;
    }
    out.styled_text(
        px + 4.0,
        rect.y + 33.5,
        crystal_label.clone(),
        FONT_CAPTION,
        FontStyle::Semibold,
        Some((rect.right() - px - 14.0).max(40.0)),
        if shielded {
            tokens.func_fluid.fg
        } else {
            tokens.text_secondary
        },
        Align::Left,
    );

    crate::draw::hint_progress(out, "mainline_boss_bar", rect, &name, &hp_text);
    crate::draw::hint_label_id(
        out,
        "mainline_crystals",
        crystals_rect,
        &crystal_label,
        Some(&format!("{alive}/{CRYSTAL_TOTAL}")),
    );
    Some(rect)
}
