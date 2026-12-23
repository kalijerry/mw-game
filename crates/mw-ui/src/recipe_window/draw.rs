//! 配方窗口的绘制。

use mw_items::{BookmarkStore, ItemRegistry, ItemStack};

use super::actions::{draw_card_actions, draw_plus};
use super::header::{hover_wash, nav_buttons, step_row, tabs};
use super::layout::{layout, CardPlace};
use super::names::{fluid_color, fluid_name, station_name};
use super::{Card, Cell, Page};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::inventory_screen::fill::FillPreview;
use crate::pixel::{arrow, raised, sunken, ART, RAISED, SUNKEN};
use crate::theme::*;
use crate::widgets::{button_state, count_label, durability_bar, ButtonState};

fn surface(out: &mut DrawList, r: Rect) {
    if out.look.palette().is_some() {
        raised(out, r, RAISED);
    } else {
        out.fill(r, PANEL);
        out.frame(r, PANEL_EDGE, 2.0);
        out.frame(r.inset(2.0), PANEL_LIGHT, 1.0);
    }
}

fn item_icon(out: &mut DrawList, reg: &ItemRegistry, r: Rect, s: ItemStack) {
    out.item(r.inset(3.0), s.item, Color::rgb(reg.get(s.item).color));
    durability_bar(out, reg, r, s);
    count_label(out, r, s.count);
}

fn cell(out: &mut DrawList, reg: &ItemRegistry, r: Rect, c: &Cell, hover: bool) {
    if out.look.palette().is_some() {
        sunken(out, r, SUNKEN);
    } else {
        out.fill(r, SLOT);
        out.frame(r, PANEL_EDGE, 1.0);
    }
    match c {
        Cell::Empty => {}
        Cell::Item { stack, missing } => {
            if *missing {
                let tint = out.look.text(WARN).with_alpha(90);
                out.fill(r.inset(ART), tint);
            }
            item_icon(out, reg, r, *stack);
        }
        Cell::Fluid { key, ml } => {
            out.fill(r.inset(2.0 * ART), fluid_color(key));
            let first: String = fluid_name(key).chars().take(1).collect();
            out.text(
                r.x + r.w / 2.0,
                r.y + 6.0,
                first,
                TEXT_SIZE,
                TEXT,
                Align::Center,
            );
            out.text(
                r.right() - 2.0,
                r.bottom() - 12.0,
                ml.to_string(),
                TEXT_SIZE - 3.0,
                TEXT,
                Align::Right,
            );
        }
    }
    if hover && *c != Cell::Empty {
        out.fill(r.inset(ART), hover_wash(out));
        out.frame(r, ACCENT, 1.0);
    }
}

fn recipe_card(
    out: &mut DrawList,
    reg: &ItemRegistry,
    place: &CardPlace,
    card: &Card,
    bookmarks: &BookmarkStore,
    pointer: (f32, f32),
) {
    surface(out, place.rect);
    let a = place.arrow;
    let arrow_c = out.look.text(TEXT_DIM);
    out.fill(
        Rect::new(a.x, a.y + a.h / 2.0 - 4.0, a.w - 10.0, 8.0),
        arrow_c,
    );
    arrow(
        out,
        Rect::new(a.right() - 12.0, a.y, 12.0, a.h),
        true,
        arrow_c,
    );
    for (r, c) in &place.cells {
        cell(out, reg, *r, c, r.contains(pointer.0, pointer.1));
    }
    draw_card_actions(out, place.rect, card.recipe.as_deref(), bookmarks, pointer);
    let right = if card.recipe.is_some() {
        place.rect.right() - 50.0
    } else {
        place.rect.right() - 8.0
    };
    if card.shapeless {
        out.text(
            right,
            place.rect.y + 8.0,
            crate::i18n::tr("ui.lookup.shapeless"),
            TEXT_SIZE - 1.0,
            TEXT_DIM,
            Align::Right,
        );
    }
    if let Some(ok) = card.craftable {
        let (key, color) = if ok {
            ("ui.recipe.avail.ok", GOOD)
        } else {
            ("ui.recipe.avail.missing", WARN)
        };
        let y = if card.process.is_some() {
            place.rect.y + 8.0
        } else {
            place.arrow.y - 18.0
        };
        let x = if card.process.is_some() {
            right
        } else {
            place.arrow.x + place.arrow.w / 2.0
        };
        let align = if card.process.is_some() {
            Align::Right
        } else {
            Align::Center
        };
        out.text(x, y, crate::i18n::tr(key), TEXT_SIZE - 2.0, color, align);
    }
    if let Some((time_ms, energy)) = card.process {
        let sec = format!("{:.1}", time_ms as f32 / 1000.0);
        let line = crate::i18n::tr_args(
            "ui.recipe.process",
            &[
                ("sec", &sec),
                ("energy", &energy.to_string()),
                ("power", &crate::recipe_card::power(energy, time_ms)),
            ],
        );
        out.text(
            place.rect.x + 8.0,
            place.rect.bottom() - 20.0,
            line,
            TEXT_SIZE - 1.0,
            TEXT_DIM,
            Align::Left,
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
    tabs(out, reg, &l, page, pointer);
    surface(out, l.body);
    nav_buttons(out, &l, can_forward, pointer);
    if page.categories.is_empty() {
        let at = l.body;
        out.text(
            at.x + at.w / 2.0,
            at.y + at.h / 2.0,
            crate::i18n::tr("ui.recipe.none"),
            TEXT_SIZE,
            TEXT,
            Align::Center,
        );
        return;
    }
    let flow_state = ButtonState {
        hover: l.flow.contains(pointer.0, pointer.1),
        ..ButtonState::default()
    };
    button_state(out, l.flow, &crate::i18n::tr("ui.flow.open"), flow_state);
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
            crate::bookmark_rail::craft_btn::draw_chain_btn(
                out,
                place.chain,
                place.chain.contains(pointer.0, pointer.1),
                preview.state == crate::inventory_screen::fill::FillState::Ready
                    || !preview.chain_craftable_slots.is_empty(),
            );
            draw_plus(out, place.plus, preview.state, pointer);
        }
    }
}
