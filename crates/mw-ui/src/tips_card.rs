//! 富文本分层提示卡通用绘制原语：标题+类别胶囊、等宽副标题、图标键值行、耐久条与脚标。
//!
//! 全部绘制零发声，自适应暗色「暮锻」、浅色「瓷昼」与经典外观。

use crate::draw::{Align, Color, DrawList, FontStyle, IconKind, Rect};
use crate::skin::Look;
use crate::tokens::{Elevation, Radius, FONT_BODY, FONT_CAPTION, FONT_MICRO};
use crate::widgets::text_width_at;

/// 富文本提示卡中的单行内容。
#[derive(Clone, Debug, PartialEq)]
pub enum RichTipRow {
    /// 带前置语义图标的键值行。
    IconLine {
        /// 前置语义图标。
        icon: IconKind,
        /// 图标与文字色调。
        color: Color,
        /// 行文字。
        text: String,
        /// 是否使用等宽数字字体。
        mono: bool,
    },
    /// 细分隔线。
    Divider,
    /// 工具/护甲耐久进度条与数值读数。
    Durability {
        /// 当前耐久。
        cur: u32,
        /// 最大耐久。
        max: u32,
        /// 读数文案。
        label: String,
    },
    /// 弱化底部的次要脚标行。
    Footer(String),
    /// 储物容量进度条与读数（收纳袋权重 / 便携箱槽位数）。
    CapacityBar {
        /// 当前占用。
        used: u32,
        /// 容量上限。
        max: u32,
        /// 读数文案。
        label: String,
    },
    /// 收纳袋内容缩略图网格，支持高亮当前滚轮选中项。
    ItemGrid {
        /// `(物品编号, 主色, 件数)`。
        items: Vec<(mw_items::ItemId, Color, u32)>,
        /// 当前选中下标。
        selected: Option<usize>,
    },
}

/// 富文本提示卡完整描述。
#[derive(Clone, Debug, PartialEq)]
pub struct RichTooltip {
    /// 首行标题。
    pub title: String,
    /// 右侧类别色标胶囊文案。
    pub badge: Option<(String, Color)>,
    /// 次行等宽标准名或副标题。
    pub subtitle: Option<String>,
    /// 主体分层行。
    pub rows: Vec<RichTipRow>,
}

/// 渲染通用富文本分层提示卡（零发声，自动避让视口边界）。
pub fn draw_rich_tooltip(
    out: &mut DrawList,
    tip: &RichTooltip,
    x: f32,
    y: f32,
    screen: (f32, f32),
) {
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let pad = 8.0;
    let badge_w = tip
        .badge
        .as_ref()
        .map_or(0.0, |(t, _)| text_width_at(t, FONT_MICRO) + 12.0);
    let mut content_w =
        text_width_at(&tip.title, FONT_BODY) + if badge_w > 0.0 { badge_w + 10.0 } else { 0.0 };
    if let Some(sub) = &tip.subtitle {
        content_w = content_w.max(text_width_at(sub, FONT_MICRO));
    }
    let mut body_h = 18.0 + if tip.subtitle.is_some() { 14.0 } else { 0.0 };
    if !tip.rows.is_empty() {
        body_h += 7.0;
    }
    for row in &tip.rows {
        match row {
            RichTipRow::IconLine { text, .. } => {
                content_w = content_w.max(text_width_at(text, FONT_CAPTION) + 16.0);
                body_h += 16.0;
            }
            RichTipRow::Divider => body_h += 7.0,
            RichTipRow::Durability { label, .. } => {
                content_w = content_w.max(text_width_at(label, FONT_CAPTION).max(110.0));
                body_h += 22.0;
            }
            RichTipRow::Footer(text) => {
                content_w = content_w.max(text_width_at(text, FONT_MICRO));
                body_h += 14.0;
            }
            RichTipRow::CapacityBar { label, .. } => {
                let (rw, rh) = crate::tips_storage::measure_capacity_bar(label);
                content_w = content_w.max(rw);
                body_h += rh;
            }
            RichTipRow::ItemGrid { items, .. } => {
                let (rw, rh) = crate::tips_storage::measure_item_grid(items.len());
                content_w = content_w.max(rw);
                body_h += rh;
            }
        }
    }
    let w = (content_w + 2.0 * pad).clamp(112.0, (screen.0 - 12.0).max(112.0));
    let h = (body_h + 2.0 * pad).min((screen.1 - 8.0).max(40.0));
    let tx = if x + 14.0 + w > screen.0 {
        (x - 14.0 - w).max(4.0)
    } else {
        (x + 14.0).max(4.0)
    };
    let ty = if y + 14.0 + h > screen.1 {
        (y - 14.0 - h).max(4.0)
    } else {
        (y + 14.0).max(4.0)
    };
    let r = Rect::new(tx, ty, w, h);
    let rad = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    if !classic {
        if let Some(sh) = Elevation::E4.shadow(rad) {
            out.shadow(r, sh);
        }
    }
    out.skin("tooltip", r, |out| {
        out.fill_rounded(r, rad, tokens.surface_elevated);
        if !classic {
            out.highlight_edge(r, rad, tokens.border_highlight);
        }
        out.frame_rounded(
            r,
            rad,
            tokens.border_default,
            if classic { 2.0 } else { 1.0 },
        );
    });

    let inner = r.inset(pad);
    let mut cy = inner.y;
    out.styled_text(
        inner.x,
        cy,
        &tip.title,
        FONT_BODY,
        FontStyle::Semibold,
        Some((inner.w - badge_w - 4.0).max(32.0)),
        tokens.text_primary,
        Align::Left,
    );
    if let Some((b_text, b_color)) = &tip.badge {
        let br = Rect::new(inner.right() - badge_w, cy + 1.0, badge_w, 14.0);
        let brad = if classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        out.fill_rounded(br, brad, b_color.with_alpha(48));
        out.frame_rounded(br, brad, b_color.with_alpha(180), 1.0);
        out.styled_text(
            br.x + br.w * 0.5,
            br.y + 1.5,
            b_text,
            FONT_MICRO,
            FontStyle::Semibold,
            Some(br.w - 4.0),
            *b_color,
            Align::Center,
        );
    }
    cy += 18.0;
    if let Some(sub) = &tip.subtitle {
        out.styled_text(
            inner.x,
            cy,
            sub,
            FONT_MICRO,
            FontStyle::MonoNumeric,
            Some(inner.w),
            tokens.text_secondary,
            Align::Left,
        );
        cy += 14.0;
    }
    if !tip.rows.is_empty() {
        out.fill(
            Rect::new(inner.x, cy + 2.0, inner.w, 1.0),
            tokens.border_subtle,
        );
        cy += 7.0;
    }
    for row in &tip.rows {
        if cy >= inner.bottom() {
            break;
        }
        match row {
            RichTipRow::Divider => {
                out.fill(
                    Rect::new(inner.x, cy + 3.0, inner.w, 1.0),
                    tokens.border_subtle,
                );
                cy += 7.0;
            }
            RichTipRow::IconLine {
                icon,
                color,
                text,
                mono,
            } => {
                out.icon(Rect::new(inner.x, cy + 1.5, 11.0, 11.0), *icon, *color);
                out.styled_text(
                    inner.x + 15.0,
                    cy,
                    text,
                    FONT_CAPTION,
                    if *mono {
                        FontStyle::MonoNumeric
                    } else {
                        FontStyle::Regular
                    },
                    Some((inner.w - 15.0).max(20.0)),
                    *color,
                    Align::Left,
                );
                cy += 16.0;
            }
            RichTipRow::Durability { cur, max, label } => {
                let frac = if *max > 0 {
                    (*cur as f32 / *max as f32).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let bar_c = if frac > 0.5 {
                    tokens.func_logistics.fg
                } else if frac > 0.2 {
                    tokens.func_power.fg
                } else {
                    tokens.func_danger.fg
                };
                out.styled_text(
                    inner.x,
                    cy,
                    label,
                    FONT_MICRO,
                    FontStyle::MonoNumeric,
                    Some(inner.w),
                    tokens.text_secondary,
                    Align::Left,
                );
                let track = Rect::new(inner.x, cy + 13.0, inner.w, 4.0);
                out.fill(track, tokens.surface_recessed);
                out.fill(Rect::new(track.x, track.y, track.w * frac, track.h), bar_c);
                cy += 22.0;
            }
            RichTipRow::Footer(text) => {
                out.styled_text(
                    inner.x,
                    cy,
                    text,
                    FONT_MICRO,
                    FontStyle::Regular,
                    Some(inner.w),
                    tokens.text_secondary,
                    Align::Left,
                );
                cy += 14.0;
            }
            RichTipRow::CapacityBar { used, max, label } => {
                cy = crate::tips_storage::draw_capacity_bar(out, inner, cy, *used, *max, label);
            }
            RichTipRow::ItemGrid { items, selected } => {
                cy = crate::tips_storage::draw_item_grid(out, inner, cy, items, *selected);
            }
        }
    }
}
