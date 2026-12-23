//! 配方窗口顶部的页签、后退/前进/关闭按钮与可点击工位标题行绘制。

use mw_items::ItemRegistry;

use super::layout::Layout;
use super::names::{station_item, station_name};
use super::Page;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::pixel::{arrow, raised, ART, RAISED};
use crate::theme::*;
use crate::widgets::{button_state, ButtonState};

pub(super) fn hover_wash(out: &DrawList) -> Color {
    out.look
        .palette()
        .map_or(SLOT_HOVER.with_alpha(150), |p| p.well_hover.with_alpha(150))
}

pub(super) fn win_button(out: &mut DrawList, r: Rect, hover: bool, enabled: bool) {
    let state = ButtonState {
        hover,
        enabled,
        ..ButtonState::default()
    };
    button_state(out, r, "", state);
}

pub(super) fn nav_buttons(out: &mut DrawList, l: &Layout, can_forward: bool, pointer: (f32, f32)) {
    let fg = out.look.text(TEXT);
    let dim = out.look.text(TEXT_DIM);
    win_button(out, l.back, l.back.contains(pointer.0, pointer.1), true);
    arrow(out, l.back, false, fg);

    win_button(
        out,
        l.forward,
        l.forward.contains(pointer.0, pointer.1),
        can_forward,
    );
    arrow(out, l.forward, true, if can_forward { fg } else { dim });

    win_button(out, l.close, l.close.contains(pointer.0, pointer.1), true);
    out.text(
        l.close.x + l.close.w / 2.0,
        l.close.y + 3.0,
        "×",
        TITLE_SIZE,
        TEXT,
        Align::Center,
    );
}

pub(super) fn step_row(
    out: &mut DrawList,
    row: (Rect, Rect),
    label: &str,
    clickable: bool,
    pointer: (f32, f32),
) {
    let (l, r) = row;
    let strip = Rect::new(l.right() + 4.0, l.y, r.x - l.right() - 8.0, l.h);
    out.fill(strip, PANEL_LIGHT);
    if clickable && strip.contains(pointer.0, pointer.1) {
        out.fill(strip, hover_wash(out));
        out.frame(strip, ACCENT, 1.0);
    }
    let fg = out.look.text(TEXT);
    for (b, right) in [(l, false), (r, true)] {
        win_button(out, b, b.contains(pointer.0, pointer.1), true);
        arrow(out, b, right, fg);
    }
    out.text(
        strip.x + strip.w / 2.0,
        strip.y + 3.0,
        label,
        TEXT_SIZE,
        TEXT,
        Align::Center,
    );
}

pub(super) fn tabs(
    out: &mut DrawList,
    reg: &ItemRegistry,
    l: &Layout,
    page: &Page,
    pointer: (f32, f32),
) {
    for &(i, r) in &l.tabs {
        let station = &page.categories[i];
        let on = i == page.category;
        let tab = Rect::new(r.x, r.y + if on { 0.0 } else { 3.0 }, r.w, r.h);
        if out.look.palette().is_some() {
            raised(out, tab, RAISED);
            if !on {
                out.fill(tab.inset(2.0 * ART), PANEL_LIGHT);
            }
        } else {
            out.fill(tab, if on { PANEL_LIGHT } else { SLOT });
            out.frame(tab, if on { ACCENT } else { PANEL_EDGE }, 1.0);
        }
        if on {
            out.fill(Rect::new(tab.x, tab.y, tab.w, ART), ACCENT);
        }
        let side = (tab.w - 6.0).min(22.0);
        let icon = Rect::new(tab.x + (tab.w - side) / 2.0, tab.y + 5.0, side, side);
        match station_item(reg, station) {
            Some(id) => out.item(icon, id, Color::rgb(reg.get(id).color)),
            None => {
                let first: String = station_name(reg, station).chars().take(1).collect();
                out.text(
                    tab.x + tab.w / 2.0,
                    tab.y + 8.0,
                    first,
                    TEXT_SIZE,
                    TEXT,
                    Align::Center,
                );
            }
        }
        if tab.contains(pointer.0, pointer.1) {
            out.fill(tab.inset(ART), hover_wash(out));
            out.frame(tab, ACCENT, 1.0);
        }
    }
}
