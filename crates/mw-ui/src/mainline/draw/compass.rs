//! 圣所线索方位标提取与紧凑绘制：纯 UI 层零依赖实现。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args, LangTable, BUILTIN_ZH_CN};
use crate::measure::{FallbackMeasure, TextMeasure};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_BODY, FONT_CAPTION};

use std::sync::LazyLock;

/// 从 `sanctum_hint` 文本提取的紧凑方位指示。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SanctumMarker {
    /// 紧凑方向箭头或抵达标记。
    pub arrow: &'static str,
    /// 是否已抵达圣所范围。
    pub arrived: bool,
    key: Option<&'static str>,
}

// 权威端格式化的线索固定为中文，即使当前客户端使用英文或自定义语言。
const MARKERS: [(&str, &str, &str); 10] = [
    ("desk.hud.dir.n", "N", "↑"),
    ("desk.hud.dir.ne", "NE", "↗"),
    ("desk.hud.dir.e", "E", "→"),
    ("desk.hud.dir.se", "SE", "↘"),
    ("desk.hud.dir.s", "S", "↓"),
    ("desk.hud.dir.sw", "SW", "↙"),
    ("desk.hud.dir.w", "W", "←"),
    ("desk.hud.dir.nw", "NW", "↖"),
    ("ui.mainline.sanctum_arrived", "arrived", "◆"),
    ("ui.mainline.sanctum_here", "here", "◆"),
];
static SERVER_WORDS: LazyLock<[String; MARKERS.len()]> = LazyLock::new(|| {
    let zh = LangTable::from_text(BUILTIN_ZH_CN).expect("valid built-in language");
    MARKERS.map(|(key, _, _)| zh.get(key).expect("built-in compass label").to_owned())
});

/// 只认开头的完整方位词，避免把线索里的地名误读成方位。
pub(super) fn extract_sanctum_marker(hint: &str) -> SanctumMarker {
    let head = hint
        .trim()
        .split(|c: char| c.is_whitespace() || matches!(c, '·' | '/' | '-'))
        .next()
        .unwrap_or_default();
    for ((key, code, arrow), word) in MARKERS.into_iter().zip(SERVER_WORDS.iter()) {
        if head == word || head.eq_ignore_ascii_case(code) {
            return SanctumMarker {
                arrow,
                arrived: arrow == "◆",
                key: Some(key),
            };
        }
    }
    SanctumMarker {
        arrow: "◈",
        arrived: false,
        key: None,
    }
}

fn localized_hint(marker: SanctumMarker, hint: &str) -> String {
    let Some(key) = marker.key else {
        return hint.to_owned();
    };
    let dir = tr(key);
    if marker.arrived {
        return dir;
    }
    let Some((_, distance)) = hint.split_once('·') else {
        return hint.to_owned();
    };
    let digits = distance
        .trim()
        .trim_end_matches(|c: char| !c.is_ascii_digit());
    if digits.parse::<u64>().is_err() {
        return hint.to_owned();
    }
    tr_args(
        "ui.mainline.sanctum_distance",
        &[("dir", &dir), ("n", digits)],
    )
}

/// 在卡片内绘制带紧凑方向角标的圣所线索行，返回占用高度。
pub(super) fn measure_sanctum_row(
    hint: &str,
    inner_w: f32,
) -> (SanctumMarker, String, f32, f32, f32) {
    let measure = FallbackMeasure;
    let marker = extract_sanctum_marker(hint);
    let label = tr_args(
        "ui.mainline.sanctum_hint",
        &[("hint", &localized_hint(marker, hint))],
    );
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
    fn server_directions_work_in_english() {
        crate::i18n::with_override(crate::i18n::build_localizer("en_us", &[]), || {
            let (marker, label, ..) = measure_sanctum_row("东北 · 320格", 300.);
            assert_eq!(marker.arrow, "↗");
            assert_eq!(label, "Sanctum: NE · 320 blocks");
            assert_eq!(
                measure_sanctum_row("已抵达圣所", 300.).1,
                "Sanctum: Arrived"
            );
        });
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
