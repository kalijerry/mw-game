//! 魔法玩法包 HUD 进度卡片、收起态摘要与失稳预警横幅绘制。

use super::{MagicHudView, MagicWarpAlert};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION, FONT_TITLE};

const CARD_PAD_X: f32 = 8.0;
const CARD_PAD_Y: f32 = 6.0;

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

/// 绘制魔法主线进度卡片（支持收起态），返回实际占用逻辑矩形。
pub fn draw_magic_hud_card(
    out: &mut DrawList,
    origin: (f32, f32),
    max_w: f32,
    view: &MagicHudView,
) -> Option<Rect> {
    if max_w < 110.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let measure = FallbackMeasure;
    let inner_w = (max_w - CARD_PAD_X * 2.0 - 6.0).max(72.0);
    let done = view.victory_completed.to_string();
    let total = view.victory_total.to_string();
    let pct = view.field_pct.min(100).to_string();

    let (accent, border_w) = match view.warp_alert {
        MagicWarpAlert::Stop => (tokens.func_danger.fg, 2.0),
        MagicWarpAlert::Warn => (tokens.func_power.fg, 1.5),
        MagicWarpAlert::Normal if view.field_low() => (tokens.func_power.fg, 1.5),
        MagicWarpAlert::Normal if view.victory_settled => (tokens.func_logistics.fg, 1.0),
        MagicWarpAlert::Normal => (tokens.accent_primary.fg, 1.0),
    };

    if view.collapsed {
        let mut text = crate::i18n::tr_args(
            "ui.magic.hud.collapsed",
            &[("done", &done), ("total", &total), ("pct", &pct)],
        );
        if let Some(badge) = view.warp_badge() {
            text.push_str(" · ");
            text.push_str(&badge);
        } else if view.field_low() {
            text.push_str(" · [~]");
        }
        let body_h = measure.line_height(FontStyle::Semibold, FONT_BODY);
        let w = (measure.width(&text, FontStyle::Semibold, FONT_BODY) + CARD_PAD_X * 2.0 + 6.0)
            .clamp(120.0, max_w);
        let rect = Rect::new(origin.0, origin.1, w, body_h + CARD_PAD_Y * 2.0);
        out.skin("panel_hud", rect, |out| {
            out.fill_rounded(rect, r, tokens.surface_hud);
            out.frame_rounded(rect, r, accent, border_w);
        });
        out.fill(Rect::new(rect.x, rect.y, 3.0, rect.h), accent);
        out.styled_text(
            rect.x + CARD_PAD_X + 3.0,
            rect.y + CARD_PAD_Y,
            text,
            FONT_BODY,
            FontStyle::Semibold,
            Some(inner_w),
            tokens.text_primary,
            Align::Left,
        );
        let val = format!("{done}/{total}");
        crate::draw::hint_label_id(out, "magic_hud_card", rect, "magic_hud", Some(&val));
        return Some(rect);
    }

    let title = crate::i18n::tr("ui.magic.hud.title");
    let stage = crate::i18n::tr(view.stage_key());
    let progress = crate::i18n::tr_args(
        "ui.magic.hud.progress",
        &[("done", &done), ("total", &total), ("stage", &stage)],
    );
    let field_line = crate::i18n::tr_args("ui.magic.hud.field", &[("pct", &pct)]);
    let mut lines: Vec<(String, bool, Option<&'static str>)> = Vec::new();
    for line in wrap_lines(&progress, inner_w, FontStyle::Regular, FONT_BODY) {
        lines.push((line, false, None));
    }
    for line in wrap_lines(&view.gap_line(), inner_w, FontStyle::Regular, FONT_BODY) {
        lines.push((line, false, None));
    }
    lines.push((field_line, false, None));
    if view.field_low() {
        let low = crate::i18n::tr_args(
            "ui.magic.hud.field_low",
            &[("min", &view.field_low_threshold.to_string())],
        );
        for line in wrap_lines(&low, inner_w, FontStyle::Semibold, FONT_BODY) {
            lines.push((line, true, Some("magic_field_warning")));
        }
    }
    if let Some(badge) = view.warp_badge() {
        lines.push((badge, true, Some("magic_warp_alert")));
    }
    if view.victory_settled {
        lines.push((
            crate::i18n::tr("ui.magic.hud.cleared_badge"),
            true,
            Some("magic_cleared_badge"),
        ));
    }

    let title_h = measure.line_height(FontStyle::Semibold, FONT_TITLE);
    let body_h = measure.line_height(FontStyle::Regular, FONT_BODY);
    let card_h = CARD_PAD_Y * 2.0 + title_h + 3.0 + body_h * lines.len() as f32;
    let mut widest = measure.width(&title, FontStyle::Semibold, FONT_TITLE);
    for (line, bold, _) in &lines {
        let st = if *bold {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        };
        widest = widest.max(measure.width(line, st, FONT_BODY));
    }
    let card_w = (widest + CARD_PAD_X * 2.0 + 6.0).clamp(160.0, max_w);
    let rect = Rect::new(origin.0, origin.1, card_w, card_h);

    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_hud);
        if !classic {
            out.highlight_edge(rect, r, tokens.border_highlight);
        }
        out.frame_rounded(rect, r, tokens.border_default, border_w);
    });
    out.fill(Rect::new(rect.x, rect.y, 3.0, rect.h), accent);

    let tx = rect.x + CARD_PAD_X + 3.0;
    let mut ty = rect.y + CARD_PAD_Y;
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

    for (line, bold, sem_id) in &lines {
        let color = if *bold { accent } else { tokens.text_secondary };
        let style = if *bold {
            FontStyle::Semibold
        } else {
            FontStyle::Regular
        };
        out.styled_text(
            tx,
            ty,
            line.clone(),
            FONT_BODY,
            style,
            Some(inner_w),
            color,
            Align::Left,
        );
        if let Some(id) = sem_id {
            let line_r = Rect::new(tx, ty, inner_w, body_h);
            crate::draw::hint_label_id(out, id, line_r, line, Some(line));
        }
        ty += body_h;
    }

    let val = format!("{done}/{total}");
    crate::draw::hint_label_id(out, "magic_hud_card", rect, "magic_hud", Some(&val));
    Some(rect)
}

/// 当失稳预警、失稳停机或谐场低于阈值时，在顶部居中绘制高辨识横幅。
pub fn draw_magic_warp_banner(
    out: &mut DrawList,
    center_x: f32,
    top_y: f32,
    max_w: f32,
    view: &MagicHudView,
) -> Option<Rect> {
    let text = view.banner_text()?;
    if max_w < 140.0 {
        return None;
    }
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let (accent, border_w) = match view.warp_alert {
        MagicWarpAlert::Stop => (tokens.func_danger.fg, 2.0),
        MagicWarpAlert::Warn | MagicWarpAlert::Normal => (tokens.func_power.fg, 1.5),
    };
    let measure = FallbackMeasure;
    let inner_w = (max_w - 24.0).max(80.0);
    let lines = wrap_lines(&text, inner_w, FontStyle::Semibold, FONT_CAPTION);
    let line_h = measure.line_height(FontStyle::Semibold, FONT_CAPTION);
    let widest = lines
        .iter()
        .map(|l| measure.width(l, FontStyle::Semibold, FONT_CAPTION))
        .fold(0.0_f32, f32::max);
    let w = (widest + 24.0).clamp(160.0, max_w);
    let h = 10.0 + line_h * lines.len() as f32;
    let rect = Rect::new((center_x - w * 0.5).floor(), top_y, w, h);

    out.skin("panel_hud", rect, |out| {
        out.fill_rounded(rect, r, tokens.surface_hud);
        out.frame_rounded(rect, r, accent, border_w);
    });
    out.fill(Rect::new(rect.x, rect.y, 4.0, rect.h), accent);

    let mut ty = rect.y + 5.0;
    for line in &lines {
        out.styled_text(
            rect.x + 12.0,
            ty,
            line.clone(),
            FONT_CAPTION,
            FontStyle::Semibold,
            Some(inner_w),
            tokens.text_primary,
            Align::Left,
        );
        ty += line_h;
    }

    let sev = match view.warp_alert {
        MagicWarpAlert::Stop => "stop",
        MagicWarpAlert::Warn => "warn",
        MagicWarpAlert::Normal => "field_low",
    };
    crate::draw::hint_label_id(out, "magic_warp_banner", rect, &text, Some(sev));
    Some(rect)
}
