//! 圣所线索方位标提取与紧凑绘制：纯 UI 层零依赖实现。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};

/// 从 `sanctum_hint` 文本提取的紧凑方位指示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SanctumMarker {
    /// 紧凑方向箭头或抵达标记。
    pub arrow: &'static str,
    /// 是否已抵达圣所范围。
    pub arrived: bool,
}

/// 从中文或英文方位线索提取方向箭头与抵达状态。
///
/// 复合方位（如「东北」「东南」「西南」「西北」）优先于单字方位匹配；
/// 未识别的非空线索回退为通用菱形定位标 `◈`。
pub(super) fn extract_sanctum_marker(hint: &str) -> SanctumMarker {
    let text = hint.trim();
    if text.contains("已抵达") || text.contains("此处") {
        return SanctumMarker {
            arrow: "◆",
            arrived: true,
        };
    }
    const ZH_DIRS: [(&str, &str); 8] = [
        ("东北", "↗"),
        ("东南", "↘"),
        ("西南", "↙"),
        ("西北", "↖"),
        ("北", "↑"),
        ("东", "→"),
        ("南", "↓"),
        ("西", "←"),
    ];
    for (word, arrow) in ZH_DIRS {
        if text.contains(word) {
            return SanctumMarker {
                arrow,
                arrived: false,
            };
        }
    }
    let head = text
        .split(|c: char| c.is_whitespace() || c == '·' || c == '/' || c == '-')
        .next()
        .unwrap_or("");
    if head.eq_ignore_ascii_case("arrived") || head.eq_ignore_ascii_case("here") {
        return SanctumMarker {
            arrow: "◆",
            arrived: true,
        };
    }
    const EN_DIRS: [(&str, &str); 8] = [
        ("NE", "↗"),
        ("SE", "↘"),
        ("SW", "↙"),
        ("NW", "↖"),
        ("N", "↑"),
        ("E", "→"),
        ("S", "↓"),
        ("W", "←"),
    ];
    for (code, arrow) in EN_DIRS {
        if head.eq_ignore_ascii_case(code) {
            return SanctumMarker {
                arrow,
                arrived: false,
            };
        }
    }
    SanctumMarker {
        arrow: "◈",
        arrived: false,
    }
}

/// 在卡片内绘制带紧凑方向角标的圣所线索行，返回占用高度。
pub(super) fn measure_sanctum_row(
    hint: &str,
    inner_w: f32,
) -> (SanctumMarker, String, f32, f32, f32) {
    let measure = FallbackMeasure;
    let marker = extract_sanctum_marker(hint);
    let label = crate::i18n::tr_args("ui.mainline.sanctum_hint", &[("hint", hint)]);
    let badge_w = 18.0;
    let gap = 4.0;
    let line_h = measure.line_height(FontStyle::Regular, FONT_BODY);
    let width = badge_w + gap + measure.width(&label, FontStyle::Regular, FONT_BODY);
    (marker, label, badge_w, width.min(inner_w), line_h.max(16.0))
}

/// 绘制圣所方向角标与文字，并登记语义节点 `mainline_sanctum`。
pub(super) fn draw_sanctum_row(
    out: &mut DrawList,
    x: f32,
    y: f32,
    inner_w: f32,
    hint: &str,
) -> f32 {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let r = if classic {
        Radius::R0.corners()
    } else {
        Radius::R1.corners()
    };
    let (marker, label, badge_w, _row_w, row_h) = measure_sanctum_row(hint, inner_w);
    let accent = if marker.arrived {
        tokens.func_logistics.fg
    } else {
        tokens.accent_primary.fg
    };
    let badge_h = (row_h - 1.0).max(14.0);
    let badge = Rect::new(x, y + 0.5, badge_w, badge_h);
    out.fill_rounded(badge, r, tokens.surface_recessed);
    out.frame_rounded(badge, r, accent, 1.0);
    out.styled_text(
        badge.x + badge.w * 0.5,
        badge.y + 1.0,
        marker.arrow.to_string(),
        FONT_CAPTION,
        FontStyle::Semibold,
        Some(badge_w - 2.0),
        accent,
        Align::Center,
    );
    let tx = badge.right() + 4.0;
    let tw = (inner_w - badge_w - 4.0).max(40.0);
    let text_color = if marker.arrived {
        tokens.func_logistics.fg
    } else {
        tokens.text_primary
    };
    out.styled_text(
        tx,
        y + 1.0,
        label.clone(),
        FONT_BODY,
        FontStyle::Regular,
        Some(tw),
        text_color,
        Align::Left,
    );
    let row_rect = Rect::new(x, y, inner_w, row_h);
    crate::draw::hint_label_id(
        out,
        "mainline_sanctum",
        row_rect,
        &label,
        Some(marker.arrow),
    );
    row_h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mainline::{draw_act_card, MainlineHudView};

    #[test]
    fn extract_marker_covers_zh_en_arrived_and_fallback() {
        for (input, arrow, arrived) in [
            ("北 · 120格", "↑", false),
            ("东北 · 320格", "↗", false),
            ("东 · 80格", "→", false),
            ("东南 · 45格", "↘", false),
            ("南 · 200格", "↓", false),
            ("西南 · 90格", "↙", false),
            ("西 · 150格", "←", false),
            ("西北 · 60格", "↖", false),
            ("已抵达圣所", "◆", true),
            ("此处 · 0格", "◆", true),
            ("N 100m", "↑", false),
            ("NE 320m", "↗", false),
            ("e 50m", "→", false),
            ("SE 10m", "↘", false),
            ("S 70m", "↓", false),
            ("SW 90m", "↙", false),
            ("W 40m", "←", false),
            ("nw 25m", "↖", false),
            ("arrived", "◆", true),
            ("here", "◆", true),
            ("未知方位", "◈", false),
        ] {
            let m = extract_sanctum_marker(input);
            assert_eq!(m.arrow, arrow, "input={input}");
            assert_eq!(m.arrived, arrived, "input={input}");
        }
    }

    #[test]
    fn act_card_emits_sanctum_marker_semantic_hint() {
        let view = MainlineHudView {
            act: 3,
            sanctum_hint: "东北 · 320格".into(),
            pedestals_lit: 1,
            ..MainlineHudView::default()
        };
        let mut out = DrawList::default();
        out.set_collect_semantics(true);
        let rect = draw_act_card(&mut out, (12.0, 12.0), 300.0, &view).expect("card drawn");
        assert!(rect.w <= 300.0 && rect.h > 48.0);
        let node = out
            .hints()
            .iter()
            .find(|h| h.id == "mainline_sanctum")
            .expect("mainline_sanctum semantic node");
        assert_eq!(node.value.as_deref(), Some("↗"));
    }
}
