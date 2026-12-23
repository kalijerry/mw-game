//! 工艺树节点卡片绘制：「暮锻曜仪」圆角工控卡片、双层暖铜根目标描边、
//! 悬停上下游高亮、等宽需求/批次读数与语义角标（循环/缺料/待选）。

use mw_items::bom::{BomSummary, IngredientPool, ProcessKind};
use mw_items::flow::{Node, Res};
use mw_items::ItemRegistry;

use super::bom_tip::process_kind_badge;
use super::draw::screen;
use super::events::card_parts;
use super::{FlowView, Scene};
use crate::draw::{Align, Color, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::metal::metal_badge;
use crate::recipe_window::{fluid_color, fluid_name, station_name};
use crate::skin::Look;
use crate::tokens::{Radius, ThemeTokens, FONT_CAPTION, FONT_MICRO};

const READABLE: f32 = 0.55;

pub(super) fn res_name(reg: &ItemRegistry, res: &Res) -> String {
    match res {
        Res::Item(i) => crate::i18n::item_def_name(reg.get(*i)),
        Res::Fluid(key) => fluid_name(key),
    }
}

pub(super) fn amount(res: &Res, n: u64) -> String {
    match res {
        Res::Item(_) => format!("×{n}"),
        Res::Fluid(_) if n < 1000 => format!("{n} mL"),
        Res::Fluid(_) => format!("{} L", (n as f64 / 100.0).round() / 10.0),
    }
}

fn icon(out: &mut DrawList, reg: &ItemRegistry, r: Rect, res: &Res) {
    match res {
        Res::Item(i) => out.item(r, *i, Color::rgb(reg.get(*i).color)),
        Res::Fluid(key) => {
            let rad = if out.look == Look::Classic {
                Radius::R0.corners()
            } else {
                Radius::R1.corners()
            };
            let liq = r.inset(r.w * 0.08);
            out.fill_rounded(liq, rad, fluid_color(key));
            out.fill(
                Rect::new(liq.x + 1.0, liq.y + 1.0, (liq.w - 2.0).max(0.0), 1.5),
                out.look.tokens().text_primary.with_alpha(180),
            );
        }
    }
}

fn status(tokens: &ThemeTokens, node: &Node, res: &Res, have: u64) -> (String, Color) {
    let short = node.need.saturating_sub(have);
    if node.way.is_none() {
        return if short == 0 {
            (tr("ui.flow.ready"), tokens.func_logistics.fg)
        } else {
            let n = amount(res, short);
            (
                tr_args("ui.flow.missing", &[("n", &n)]),
                tokens.func_danger.fg,
            )
        };
    }
    if node.runs == 0 {
        return (tr("ui.flow.in_stock"), tokens.func_logistics.fg);
    }
    let runs = node.runs.to_string();
    (
        tr_args("ui.flow.runs", &[("n", &runs)]),
        tokens.text_secondary,
    )
}

impl FlowView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn card(
        &self,
        out: &mut DrawList,
        reg: &ItemRegistry,
        s: &Scene,
        bom: &BomSummary,
        pool: &IngredientPool,
        at: usize,
        r: Rect,
        highlight_state: CardFocus,
    ) {
        let tokens = out.look.tokens();
        let (c, z) = (s.camera, s.camera.zoom);
        let node = &s.graph.nodes[at];
        let (res, key) = (self.book.res(node.res), self.book.res_key(node.res));
        let bn = bom.nodes.iter().find(|n| n.item_key == key);
        let on = screen(c, r);
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R2.corners()
        };
        let fill = match highlight_state {
            CardFocus::Dimmed => tokens.surface_base.with_alpha(200),
            CardFocus::Normal | CardFocus::Related | CardFocus::Hovered => tokens.surface_elevated,
        };
        out.fill_rounded(on, rad, fill);
        if highlight_state != CardFocus::Dimmed {
            out.highlight_edge(on, rad, tokens.border_highlight);
        }
        let border = match highlight_state {
            CardFocus::Hovered => tokens.accent_primary.fg,
            CardFocus::Related => tokens.func_vault.fg,
            CardFocus::Dimmed => tokens.border_subtle.with_alpha(120),
            CardFocus::Normal => tokens.border_default,
        };
        out.frame_rounded(on, rad, border, (1.0 * z).max(1.0));
        if at == 0 {
            let bw = (2.0 * z).max(1.5);
            out.frame_rounded(on, rad, tokens.accent_primary.fg, bw);
            out.frame_rounded(
                on.inset(bw + 1.0),
                rad,
                tokens.accent_primary.border,
                (1.0 * z).max(0.8),
            );
        }
        let parts = card_parts(r);
        let well_r = screen(c, parts.icon.inset(-2.0));
        let well_rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        out.fill_rounded(well_r, well_rad, tokens.surface_recessed);
        out.frame_rounded(well_r, well_rad, tokens.border_subtle, 1.0);
        icon(out, reg, screen(c, parts.icon), res);
        if z < READABLE {
            return;
        }
        let st = node
            .way
            .map(|w| self.book.ways(node.res)[w].station.as_str());
        let kind = bn.map_or_else(|| ProcessKind::from_station(st), |n| n.process_kind);
        let badge = process_kind_badge(kind);
        let place = st.map_or_else(|| tr("ui.flow.raw"), |s| station_name(reg, s));
        let head = match node.step {
            Some(step) => format!("{step}. [{badge}] {place}"),
            None => format!("[{badge}] {place}"),
        };
        let dim_text = if highlight_state == CardFocus::Dimmed {
            tokens.text_disabled
        } else {
            tokens.text_secondary
        };
        let main_text = if highlight_state == CardFocus::Dimmed {
            tokens.text_secondary
        } else {
            tokens.text_primary
        };
        out.styled_text(
            c.x + (r.x + 6.0) * z,
            c.y + (r.y + 4.0) * z,
            head,
            FONT_MICRO * z,
            FontStyle::Regular,
            Some((r.w - 58.0).max(20.0) * z),
            dim_text,
            Align::Left,
        );
        let title = format!("{} {}", res_name(reg, res), amount(res, node.need));
        out.styled_text(
            c.x + (r.x + 44.0) * z,
            c.y + (r.y + 22.0) * z,
            title,
            FONT_CAPTION * z,
            FontStyle::MonoNumeric,
            Some((r.w - 50.0).max(20.0) * z),
            main_text,
            Align::Left,
        );
        let (line, color) = status(tokens, node, res, pool.total(key));
        out.styled_text(
            c.x + (r.x + 44.0) * z,
            c.y + (r.y + 40.0) * z,
            line,
            FONT_MICRO * z,
            FontStyle::MonoNumeric,
            Some((r.w - 86.0).max(20.0) * z),
            if highlight_state == CardFocus::Dimmed {
                dim_text
            } else {
                color
            },
            Align::Left,
        );
        self.draw_card_controls(out, s, at, node, r, parts.toggle, bn);
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card_controls(
        &self,
        out: &mut DrawList,
        s: &Scene,
        at: usize,
        node: &Node,
        r: Rect,
        toggle: Rect,
        bn: Option<&mw_items::bom::BomNode>,
    ) {
        let tokens = out.look.tokens();
        let (c, z) = (s.camera, s.camera.zoom);
        let rad = if out.look == Look::Classic {
            Radius::R0.corners()
        } else {
            Radius::R1.corners()
        };
        if let Some(rect) = self.switch_rect(node, r) {
            let now = node.way.map_or(0, |w| w + 1);
            let total = self.book.ways(node.res).len().to_string();
            let now_s = now.to_string();
            let label = if now == 0 {
                tr("ui.flow.craft")
            } else {
                tr_args("ui.flow.way", &[("n", &now_s), ("total", &total)])
            };
            let b = screen(c, rect);
            out.fill_rounded(b, rad, tokens.surface_console);
            out.frame_rounded(b, rad, tokens.border_subtle, 1.0);
            out.styled_text(
                b.x + b.w * 0.5,
                b.y + 2.0 * z,
                label,
                (FONT_MICRO - 1.0) * z,
                FontStyle::Semibold,
                Some((b.w - 4.0).max(8.0)),
                tokens.text_primary,
                Align::Center,
            );
        }
        if !node.inputs.is_empty() {
            let b = screen(c, toggle);
            out.fill_rounded(b, rad, tokens.surface_console);
            out.frame_rounded(b, rad, tokens.border_default, 1.0);
            let sym = if s.expanded[at] { "−" } else { "+" };
            out.styled_text(
                b.x + b.w * 0.5,
                b.y + (b.h - FONT_CAPTION * z) * 0.5,
                sym,
                FONT_CAPTION * z,
                FontStyle::Semibold,
                None,
                tokens.text_primary,
                Align::Center,
            );
        }
        if node.inputs.iter().any(|e| e.back) || bn.is_some_and(|n| n.cycle_broken) {
            let badge_r = Rect::new(
                c.x + (r.right() - 40.0) * z,
                c.y + (r.y + 39.0) * z,
                36.0 * z,
                14.0 * z,
            );
            metal_badge(
                out,
                badge_r,
                &tr("ui.flow.loop"),
                tokens.func_danger.fg,
                tokens.func_danger.bg,
                tokens.func_danger.border,
            );
        } else if bn.is_some_and(|n| n.unresolved) {
            let badge_r = Rect::new(
                c.x + (r.right() - 56.0) * z,
                c.y + (r.y + 39.0) * z,
                52.0 * z,
                14.0 * z,
            );
            metal_badge(
                out,
                badge_r,
                &tr("ui.flow.unresolved"),
                tokens.func_power.fg,
                tokens.func_power.bg,
                tokens.func_power.border,
            );
        }
    }
}

/// 卡片相对当前悬停节点的高亮等级。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CardFocus {
    Normal,
    Hovered,
    Related,
    Dimmed,
}
