//! 准星信息卡：看着方块、机器或掉落物时屏幕上方居中的轻量 E2 卡片。
//!
//! 左侧 28×28 图标凹槽，右侧标题 `Semibold`、来源标识徽章、细分隔线与等宽数值状态行。

use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::theme::TEXT_SIZE;
use crate::tokens::Radius;
use crate::widgets;
use mw_items::ItemId;

/// 一张信息卡的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LookCard {
    /// 左边的物品图标，没有对应物品（例如纯地形方块）时为空。
    pub icon: Option<ItemId>,
    /// 第一行名称，第二行 id 与来源，其余为详细行。
    pub lines: Vec<String>,
}

const ICON: f32 = 28.0;
const LINE: f32 = 16.0;
const PAD: f32 = 8.0;

/// 信息卡占的矩形：屏幕上方居中，过长文本按窄屏安全收束。
pub fn card_rect(card: &LookCard, size: (f32, f32)) -> Rect {
    let text = card
        .lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let sz = if i == 0 { TEXT_SIZE + 2.0 } else { TEXT_SIZE };
            widgets::text_width_at(l, sz)
        })
        .fold(0.0, f32::max);
    let max_w = (size.0 - 16.0).max(ICON + 28.0);
    let w = (text + ICON + 28.0).min(max_w);
    let extra_div = if card.lines.len() > 2 { 5.0 } else { 0.0 };
    let h = (card.lines.len() as f32 * LINE + PAD * 2.0 + extra_div).max(ICON + PAD * 2.0);
    Rect::new(((size.0 - w) / 2.0).floor().max(0.0), 10.0, w, h)
}

pub fn draw(card: &LookCard, reg: &mw_items::ItemRegistry, size: (f32, f32), out: &mut DrawList) {
    if card.lines.is_empty() {
        return;
    }
    let r = card_rect(card, size);
    let tokens = out.look.tokens();
    let classic = out.look == Look::Classic;
    let radius = if classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let bg = tokens.surface_elevated.with_alpha(228);
    let look = std::mem::take(&mut out.look);
    out.skin("look_card", r, |out| {
        out.fill_rounded(r, radius, bg);
        if !classic {
            out.highlight_edge(r, radius, tokens.border_highlight);
        }
        out.frame_rounded(r, radius, tokens.border_default, 1.0);
    });
    // 左侧 28×28 图标凹槽。
    let well = Rect::new(r.x + PAD, r.y + PAD, ICON, ICON);
    out.skin("slot", well, |out| {
        out.fill_rounded(well, radius, tokens.surface_recessed);
        out.frame_rounded(well, radius, tokens.border_subtle, 1.0);
    });
    if let Some(item) = card.icon {
        out.item(well.inset(2.0), item, Color::rgb(reg.get(item).color));
    }
    let x = well.right() + 10.0;
    let max_text_w = (r.right() - x - PAD).max(0.0);
    let mut y = r.y + PAD - 1.0;
    for (i, line) in card.lines.iter().enumerate() {
        if i == 2 {
            out.fill(Rect::new(x, y + 1.0, max_text_w, 1.0), tokens.border_subtle);
            y += 5.0;
        }
        let (size, style, color) = match i {
            0 => (TEXT_SIZE + 2.0, FontStyle::Semibold, tokens.text_primary),
            1 => (TEXT_SIZE, FontStyle::Regular, tokens.accent_primary.fg),
            _ => (TEXT_SIZE, FontStyle::MonoNumeric, tokens.text_secondary),
        };
        out.styled_text(
            x,
            y,
            line,
            size,
            style,
            Some(max_text_w),
            color,
            Align::Left,
        );
        y += LINE;
    }
    out.look = look;
}
