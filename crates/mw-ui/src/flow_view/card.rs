//! 工艺树节点卡片绘制：图标、工位徽标、循环/未解析提示与配方切换角标。

use mw_items::bom::{BomSummary, IngredientPool, ProcessKind};
use mw_items::flow::{Node, Res};
use mw_items::ItemRegistry;

use super::bom_tip::process_kind_badge;
use super::draw::screen;
use super::events::card_parts;
use super::{FlowView, Scene};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::pixel::{raised, sunken, RAISED, SUNKEN};
use crate::recipe_window::{fluid_color, fluid_name, station_name};
use crate::skin::{BAD_INK, GOOD_INK, INK, INK_DIM};
use crate::theme::{ACCENT, TEXT_SIZE, TITLE_SIZE};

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
        Res::Fluid(key) => out.fill(r.inset(r.w * 0.08), fluid_color(key)),
    }
}

fn status(node: &Node, res: &Res, have: u64) -> (String, Color) {
    let short = node.need.saturating_sub(have);
    if node.way.is_none() {
        return if short == 0 {
            (tr("ui.flow.ready"), GOOD_INK)
        } else {
            let n = amount(res, short);
            (tr_args("ui.flow.missing", &[("n", &n)]), BAD_INK)
        };
    }
    if node.runs == 0 {
        return (tr("ui.flow.in_stock"), GOOD_INK);
    }
    let runs = node.runs.to_string();
    (tr_args("ui.flow.runs", &[("n", &runs)]), INK_DIM)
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
    ) {
        let (c, z) = (s.camera, s.camera.zoom);
        let node = &s.graph.nodes[at];
        let (res, key) = (self.book.res(node.res), self.book.res_key(node.res));
        let bn = bom.nodes.iter().find(|n| n.item_key == key);
        let on = screen(c, r);
        raised(out, on, RAISED);
        if at == 0 {
            out.frame(on, ACCENT, (2.0 * z).max(1.0));
        }
        let parts = card_parts(r);
        sunken(out, screen(c, parts.icon.inset(-2.0)), SUNKEN);
        icon(out, reg, screen(c, parts.icon), res);
        if z < READABLE {
            return;
        }
        let txt = |o: &mut DrawList, x: f32, y: f32, t: String, sz: f32, col| {
            o.text(c.x + x * z, c.y + y * z, t, sz * z, col, Align::Left);
        };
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
        txt(out, r.x + 6.0, r.y + 4.0, head, TEXT_SIZE - 2.0, INK_DIM);
        let title = format!("{} {}", res_name(reg, res), amount(res, node.need));
        txt(out, r.x + 44.0, r.y + 22.0, title, TEXT_SIZE, INK);
        let (line, color) = status(node, res, pool.total(key));
        txt(out, r.x + 44.0, r.y + 40.0, line, TEXT_SIZE - 2.0, color);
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
        let (c, z) = (s.camera, s.camera.zoom);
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
            raised(out, b, RAISED);
            out.text(
                b.x + b.w / 2.0,
                b.y + z,
                label,
                (TEXT_SIZE - 3.0) * z,
                INK,
                Align::Center,
            );
        }
        if !node.inputs.is_empty() {
            let b = screen(c, toggle);
            raised(out, b, RAISED);
            let sym = if s.expanded[at] { "−" } else { "+" };
            out.text(
                b.x + b.w / 2.0,
                b.y,
                sym,
                TITLE_SIZE * z,
                INK,
                Align::Center,
            );
        }
        if node.inputs.iter().any(|e| e.back) || bn.is_some_and(|n| n.cycle_broken) {
            let x = c.x + (r.right() - 36.0) * z;
            let y = c.y + (r.y + 40.0) * z;
            out.text(
                x,
                y,
                tr("ui.flow.loop"),
                (TEXT_SIZE - 2.0) * z,
                BAD_INK,
                Align::Left,
            );
        } else if bn.is_some_and(|n| n.unresolved) {
            let x = c.x + (r.right() - 56.0) * z;
            let y = c.y + (r.y + 40.0) * z;
            out.text(
                x,
                y,
                tr("ui.flow.unresolved"),
                (TEXT_SIZE - 2.0) * z,
                ACCENT,
                Align::Left,
            );
        }
    }
}
