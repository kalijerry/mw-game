//! 配方窗口的绘制：与全屏配方页共用 `recipe_card` 卡片语言、流体液柱槽与缺料警示。

use mw_items::{BookmarkStore, ItemRegistry};

use super::actions::{draw_card_actions, draw_plus};
use super::header::{nav_buttons, step_row, tabs};
use super::layout::TAB;
use super::layout::{layout, CardPlace};
use super::names::{fluid_color, station_name};
use super::{Card, Cell, Page};
use crate::draw::{Align, DrawList, FontStyle, IconKind, Rect};
use crate::inventory_screen::fill::FillPreview;
use crate::pixel::{raised, RAISED};
use crate::recipe_card::{
    draw_avail_pill, draw_process_footer, draw_recipe_fluid_cell, draw_recipe_slot,
    draw_recipe_surface,
};
use crate::skin::Look;
use crate::theme::*;
use crate::tokens::{Radius, FONT_MICRO};
use crate::widgets::{button_state, ButtonState};

fn window_surface(out: &mut DrawList, r: Rect) {
    out.skin("panel_workbench", r, |out| {
        if out.look == Look::Classic {
            raised(out, r, RAISED);
        } else {
            let tokens = out.look.tokens();
            let rad = Radius::R3.corners();
            out.fill_rounded(r, rad, tokens.surface_base);
            out.highlight_edge(r, rad, tokens.border_highlight);
            out.frame_rounded(r, rad, tokens.border_default, 1.0);
        }
    });
}

fn cell(out: &mut DrawList, reg: &ItemRegistry, r: Rect, c: &Cell, hover: bool) {
    match c {
        Cell::Empty => draw_recipe_slot(out, reg, r, None, false, false),
        Cell::Item { stack, missing } => {
            draw_recipe_slot(out, reg, r, Some(*stack), *missing, hover);
        }
        Cell::Fluid { key, ml } => {
            draw_recipe_fluid_cell(out, r, fluid_color(key), u64::from(*ml), hover);
        }
    }
}

/// 编号带 `shardm_lab_` 的是研究完成后才能用的做法，约定见内容包的研究配方表。
fn needs_research(recipe: &str) -> bool {
    recipe.starts_with("shardm_lab_")
}

fn recipe_card(
    out: &mut DrawList,
    reg: &ItemRegistry,
    place: &CardPlace,
    card: &Card,
    bookmarks: &BookmarkStore,
    pointer: (f32, f32),
) {
    let tokens = out.look.tokens();
    draw_recipe_surface(out, place.rect);
    let a = place.arrow;
    // 没有需要物品的来历（世界里生成、箱子）不画箭头。
    if !(card.note.is_some() && card.inputs.is_empty()) {
        out.icon(
            Rect::new(
                a.x + (a.w - 16.0) * 0.5,
                a.y + (a.h - 16.0) * 0.5,
                16.0,
                16.0,
            ),
            IconKind::ArrowRight,
            tokens.text_secondary,
        );
    }
    for (r, c) in &place.cells {
        cell(out, reg, *r, c, r.contains(pointer.0, pointer.1));
    }
    draw_card_actions(out, place.rect, card.recipe.as_deref(), bookmarks, pointer);
    let right = if card.recipe.is_some() {
        place.rect.right() - 50.0
    } else {
        place.rect.right() - 8.0
    };
    // 研究做法是加工配方，不会同时无序，和“无序”共用这个角。
    let research = card.recipe.as_deref().is_some_and(needs_research);
    if card.shapeless || research {
        out.styled_text(
            right,
            place.rect.y + 8.0,
            crate::i18n::tr(if research {
                "ui.lookup.needs_research"
            } else {
                "ui.lookup.shapeless"
            }),
            FONT_MICRO,
            FontStyle::Regular,
            Some(76.0),
            tokens.text_secondary,
            Align::Right,
        );
    }
    if let Some(tier) = card.min_tier {
        out.styled_text(
            right,
            place.rect.y + 8.0,
            crate::i18n::tr_args("ui.lookup.card_tier", &[("tier", &tier.to_string())]),
            FONT_MICRO,
            FontStyle::Regular,
            Some(76.0),
            tokens.text_secondary,
            Align::Right,
        );
    }
    if let Some(ok) = card.craftable {
        if card.process.is_some() {
            draw_avail_pill(out, right, place.rect.y + 6.0, ok, card.from_nearby);
        } else if card.from_nearby {
            let py = if card.shapeless || research {
                18.0
            } else {
                6.0
            };
            draw_avail_pill(out, right, place.rect.y + py, ok, true);
        } else {
            draw_avail_pill(
                out,
                place.arrow.right() + 18.0,
                place.arrow.y - 18.0,
                ok,
                false,
            );
        }
    }
    if !card.details.is_empty() {
        // 行数多时从产物格下面排起，卡片高度见 `layout`。
        let top = place.rect.y + 48.0;
        for (i, line) in card.details.iter().enumerate() {
            out.styled_text(
                place.rect.x + 8.0,
                top + i as f32 * 12.0,
                line.clone(),
                FONT_MICRO,
                FontStyle::Regular,
                Some(place.rect.w - 16.0),
                tokens.text_secondary,
                Align::Left,
            );
        }
    } else if let Some(note) = &card.note {
        out.styled_text(
            place.rect.x + 8.0,
            place.rect.bottom() - 20.0,
            note.clone(),
            FONT_MICRO,
            FontStyle::Regular,
            Some(place.rect.w - 16.0),
            tokens.text_secondary,
            Align::Left,
        );
    }
    if let Some((time_ms, energy)) = card.process {
        draw_process_footer(
            out,
            place.rect.x + 8.0,
            place.rect.bottom() - 20.0,
            (place.rect.w - 16.0).max(60.0),
            time_ms,
            energy,
        );
    }
}

/// 画整个窗口。`fill` 按卡片给出“摆进合成格”的状态，没有按钮的卡片为 `None`。
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    out: &mut DrawList,
    reg: &ItemRegistry,
    area: Rect,
    page: &Page,
    tier: Option<u8>,
    fill: &[Option<FillPreview>],
    bookmarks: &BookmarkStore,
    can_forward: bool,
    pointer: (f32, f32),
) {
    let l = layout(area, page);
    // 页签行整行铺底：不铺的话背后窗口的标题会从页签边上露出半截。
    window_surface(
        out,
        Rect::new(l.body.x, l.body.y - TAB, l.body.w, TAB + 4.0),
    );
    tabs(out, reg, &l, page, pointer);
    window_surface(out, l.body);
    nav_buttons(out, &l, can_forward, pointer);
    if let Some(route) = page.recovery {
        super::recovery::draw(out, l.recovery, route, page.category, pointer);
    }
    if page.categories.is_empty() {
        let at = l.body;
        out.text(
            at.x + at.w / 2.0,
            at.y + at.h / 2.0,
            crate::i18n::tr(if page.no_source {
                "ui.recipe.no_source"
            } else {
                "ui.recipe.none"
            }),
            TEXT_SIZE,
            TEXT,
            Align::Center,
        );
        return;
    }
    if !page.recovery.is_some_and(|route| route.active) {
        let flow_state = ButtonState {
            hover: l.flow.contains(pointer.0, pointer.1),
            ..ButtonState::default()
        };
        button_state(out, l.flow, &crate::i18n::tr("ui.flow.open"), flow_state);
    }
    let mut title = station_name(reg, page.station());
    if let Some(t) = tier {
        title = crate::i18n::tr_args(
            "ui.lookup.station_tier",
            &[("station", &title), ("tier", &t.to_string())],
        );
    }
    step_row(out, l.title, &title, true, pointer);
    let number = format!("{}/{}", page.page + 1, page.pages);
    step_row(out, l.pager, &number, false, pointer);
    for (i, (place, card)) in l.cards.iter().zip(&page.cards).enumerate() {
        recipe_card(out, reg, place, card, bookmarks, pointer);
        if let Some(Some(preview)) = fill.get(i) {
            if preview.machine_selected.is_none() {
                crate::bookmark_rail::craft_btn::draw_chain_btn(
                    out,
                    place.chain,
                    place.chain.contains(pointer.0, pointer.1),
                    preview.state == crate::inventory_screen::fill::FillState::Ready
                        || !preview.chain_craftable_slots.is_empty(),
                );
            }
            draw_plus(out, place.plus, preview.state, pointer);
        }
    }
}
