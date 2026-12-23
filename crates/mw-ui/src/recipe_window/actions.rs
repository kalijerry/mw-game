//! 配方卡片头部的显式收藏操作按钮（收藏配方星标 / 收藏工艺链按钮）。
//!
//! 绘制、命中检测与悬停提示集中于本模块，避免撑大 `recipe_window/draw.rs`。

use mw_items::{BookmarkEntry, BookmarkStore, GroupMode};

use crate::draw::{Align, DrawList, IconKind, Rect};
use crate::inventory_screen::fill::FillState;
use crate::pixel::ART;
use crate::theme::{ACCENT, CYAN, GOOD, TEXT, TEXT_DIM, TEXT_SIZE, WARN};
use crate::widgets::{button_state, ButtonState};

const BTN: f32 = 18.0;
const BTN_GAP: f32 = 3.0;

/// 配方卡片头部的收藏动作类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CardAction {
    /// 保存锁定配方（等效 `Shift+A`）。
    SaveRecipe,
    /// 创建并保存工艺链配方组（等效 `Ctrl+Shift+A`）。
    SaveChain,
}

/// 计算单张配方卡右上角「收藏配方」与「收藏工艺链」按钮矩形。
pub(crate) fn card_action_rects(card_rect: Rect) -> (Rect, Rect) {
    let chain = Rect::new(card_rect.right() - BTN - 6.0, card_rect.y + 5.0, BTN, BTN);
    let recipe = Rect::new(chain.x - BTN - BTN_GAP, chain.y, BTN, BTN);
    (recipe, chain)
}

/// 命中测试配方卡片头部的收藏按钮。
pub(crate) fn hit_card_actions(
    card_rect: Rect,
    has_recipe: bool,
    at: (f32, f32),
) -> Option<CardAction> {
    if !has_recipe {
        return None;
    }
    let (recipe, chain) = card_action_rects(card_rect);
    if recipe.contains(at.0, at.1) {
        Some(CardAction::SaveRecipe)
    } else if chain.contains(at.0, at.1) {
        Some(CardAction::SaveChain)
    } else {
        None
    }
}

/// 绘制单张配方卡右上角的收藏配方星标按钮与收藏工艺链按钮。
pub(crate) fn draw_card_actions(
    out: &mut DrawList,
    card_rect: Rect,
    recipe_id: Option<&str>,
    bookmarks: &BookmarkStore,
    pointer: (f32, f32),
) {
    let Some(rid) = recipe_id else {
        return;
    };
    let saved = bookmarks.groups.iter().any(|g| {
        g.entries
            .iter()
            .any(|e| matches!(e, BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == rid))
    });
    let chained = bookmarks.groups.iter().any(|g| {
        g.mode == GroupMode::ChainMode
            && g.entries.iter().any(
                |e| matches!(e, BookmarkEntry::SavedRecipe { recipe_id, .. } if recipe_id == rid),
            )
    });
    let (recipe_r, chain_r) = card_action_rects(card_rect);
    let star_state = ButtonState {
        hover: recipe_r.contains(pointer.0, pointer.1),
        active: saved,
        ..ButtonState::default()
    };
    button_state(out, recipe_r, "", star_state);
    let star_color = out.look.text(if saved { ACCENT } else { TEXT });
    out.icon(recipe_r.inset(3.0), IconKind::Star, star_color);

    let chain_state = ButtonState {
        hover: chain_r.contains(pointer.0, pointer.1),
        active: chained,
        ..ButtonState::default()
    };
    button_state(out, chain_r, "", chain_state);
    let chain_color = out.look.text(if chained { CYAN } else { TEXT });
    out.text(
        chain_r.x + chain_r.w / 2.0,
        chain_r.y + 2.0,
        "⛓",
        TEXT_SIZE - 1.0,
        chain_color,
        Align::Center,
    );
}

/// 返回卡片头部收藏按钮的悬停提示文案。
pub(crate) fn tip_text(action: CardAction) -> String {
    let key = match action {
        CardAction::SaveRecipe => "ui.bookmark.save_recipe",
        CardAction::SaveChain => "ui.bookmark.save_chain",
    };
    crate::i18n::tr(key)
}

/// 绘制卡片右下角的“摆进合成格”加号按钮。
pub(crate) fn draw_plus(out: &mut DrawList, r: Rect, state: FillState, pointer: (f32, f32)) {
    let clickable = !matches!(state, FillState::NeedsBench | FillState::InventoryFull);
    let st = ButtonState {
        hover: r.contains(pointer.0, pointer.1),
        enabled: clickable,
        ..ButtonState::default()
    };
    button_state(out, r, "", st);
    let tint = match state {
        FillState::Ready => GOOD,
        FillState::Partial => ACCENT,
        FillState::Blocked => WARN,
        _ => TEXT_DIM,
    };
    let color = out.look.text(tint);
    let c = r.inset(2.0 * ART + 1.0);
    out.fill(Rect::new(c.x, c.y + c.h / 2.0 - ART / 2.0, c.w, ART), color);
    out.fill(Rect::new(c.x + c.w / 2.0 - ART / 2.0, c.y, ART, c.h), color);
}
