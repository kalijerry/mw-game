//! 流程图与扁平 BOM 的总绘制入口：连线、顶栏、浮层与悬停提示。

use mw_items::bom::{BomSummary, IngredientPool};
use mw_items::flow::Res;
use mw_items::ItemRegistry;

use super::bom_list::draw_bom_list;
use super::bom_tip::{draw_bom_tooltip, format_bom_tooltip};
use super::card::{amount, res_name};
use super::chain::{buttons, Control};
use super::layout::{Wire, CARD_H, CARD_W};
use super::{Camera, FlowView, Scene, ViewMode, HEADER};
use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::theme::{PANEL, TEXT, TEXT_DIM, TEXT_SIZE, TITLE_SIZE};
use crate::widgets::{button, tooltip_lines};

const BACK: Color = Color(24, 25, 29, 250);
const WIRES: [Color; 6] = [
    Color::rgb(0xe05252),
    Color::rgb(0xe8a13a),
    Color::rgb(0x8ccb4f),
    Color::rgb(0x3fc6c0),
    Color::rgb(0x6f8ff0),
    Color::rgb(0xc278d8),
];

pub(super) fn screen(c: Camera, r: Rect) -> Rect {
    Rect::new(
        c.x + r.x * c.zoom,
        c.y + r.y * c.zoom,
        r.w * c.zoom,
        r.h * c.zoom,
    )
}

fn wire(out: &mut DrawList, c: Camera, w: &Wire, color: Color) {
    let t = (2.0 * c.zoom).max(1.0);
    let at = |p: (f32, f32)| (c.x + p.0 * c.zoom, c.y + p.1 * c.zoom);
    for pair in w.points.windows(2) {
        let (a, b) = (at(pair[0]), at(pair[1]));
        let r = Rect::new(
            a.0.min(b.0),
            a.1.min(b.1),
            (a.0 - b.0).abs() + t,
            (a.1 - b.1).abs() + t,
        );
        out.fill(r, color);
    }
    let Some(&end) = w.points.last() else { return };
    let (x, y) = at(end);
    let s = (2.0 * c.zoom).max(1.0);
    for i in 1..=3 {
        let i = i as f32;
        out.fill(
            Rect::new(x - i * s, y - i * s + t / 2.0, s, 2.0 * i * s),
            color,
        );
    }
}

impl FlowView {
    fn tip(
        &self,
        out: &mut DrawList,
        reg: &ItemRegistry,
        s: &Scene,
        bom: &BomSummary,
        pool: &IngredientPool,
        at: usize,
    ) {
        if self.shift_held {
            let lines = format_bom_tooltip(bom, true);
            draw_bom_tooltip(out, &lines, self.pointer.0, self.pointer.1, self.size);
            return;
        }
        let node = &s.graph.nodes[at];
        let (res, key) = (self.book.res(node.res), self.book.res_key(node.res));
        let mut lines = vec![res_name(reg, res)];
        if let Some(w) = node.way {
            let way = &self.book.ways(node.res)[w];
            let each = way
                .inputs
                .iter()
                .map(|&(i, n)| {
                    let r = self.book.res(i);
                    format!("{} {}", res_name(reg, r), amount(r, n))
                })
                .collect::<Vec<_>>()
                .join(" + ");
            let gets = amount(res, way.out);
            let need = amount(res, node.need);
            let have = amount(res, pool.total(key));
            lines.push(tr_args("ui.flow.each", &[("in", &each), ("out", &gets)]));
            lines.push(tr_args(
                "ui.flow.total",
                &[("need", &need), ("have", &have)],
            ));
        }
        lines.push(tr("ui.flow.hint.focus"));
        let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
        tooltip_lines(out, &refs, self.pointer.0, self.pointer.1, self.size);
    }

    pub(crate) fn draw(&self, reg: &ItemRegistry, inv: &mw_items::Inventory, out: &mut DrawList) {
        if let Some(pool) = &self.pool_override {
            self.draw_with_pool(reg, pool, out);
        } else {
            self.draw_with_pool(reg, &IngredientPool::from_inventory(reg, inv), out);
        }
    }

    /// 使用统一只读 [`IngredientPool`] 快照绘制树状工艺视图或扁平 BOM 视图。
    pub fn draw_with_pool(&self, reg: &ItemRegistry, pool: &IngredientPool, out: &mut DrawList) {
        let bom = self.bom_summary(reg, pool);
        let stock = |r: &Res| {
            self.book
                .id(r)
                .map_or(0, |id| pool.total(self.book.res_key(id)))
        };
        let s = self.scene_from_graph(self.graph_with_stock(&stock));
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), BACK);
        let dispatch_n = self
            .dispatch_plan_for(&bom)
            .map_or(0, |p| p.order_targets.len());
        if self.view_mode == ViewMode::FlatBom {
            draw_bom_list(
                out,
                reg,
                &bom,
                &self.bom_list,
                self.size,
                self.pointer,
                self.shift_held,
            );
            self.header(out, reg, &s, dispatch_n);
            return;
        }
        let hover = self.picker.is_none().then(|| self.card_at(&s)).flatten();
        let vis =
            |r: Rect| r.right() > 0.0 && r.x < self.size.0 && r.bottom() > 0.0 && r.y < self.size.1;
        for w in &s.layout.wires {
            let base = WIRES[w.from % WIRES.len()];
            let col = match hover {
                Some(h) if h != w.from && h != w.to => base.with_alpha(50),
                _ => base,
            };
            wire(out, s.camera, w, col);
        }
        for &(at, r) in &s.layout.cards {
            if vis(screen(s.camera, Rect::new(r.x, r.y, CARD_W, CARD_H))) {
                self.card(out, reg, &s, &bom, pool, at, r);
            }
        }
        self.header(out, reg, &s, dispatch_n);
        if let Some(picker) = &self.picker {
            picker.draw(
                &self.book,
                reg,
                &self.preferred,
                self.size,
                self.pointer,
                out,
            );
        } else if let Some(at) = hover {
            self.tip(out, reg, &s, &bom, pool, at);
        }
    }

    fn header(&self, out: &mut DrawList, reg: &ItemRegistry, s: &Scene, dispatch_n: usize) {
        out.fill(Rect::new(0.0, 0.0, self.size.0, HEADER), PANEL);
        let res = self.book.res(self.target);
        let name = res_name(reg, res);
        let n = amount(res, self.count);
        let title = tr_args("ui.flow.title", &[("name", &name), ("n", &n)]);
        out.text(10.0, 7.0, title, TITLE_SIZE, TEXT, Align::Left);
        let steps = s
            .graph
            .nodes
            .iter()
            .filter(|n| n.step.is_some())
            .count()
            .to_string();
        let hint = tr_args("ui.flow.hint", &[("steps", &steps)]);
        out.text(10.0, 28.0, hint, TEXT_SIZE - 1.0, TEXT_DIM, Align::Left);
        for (control, r) in buttons(self.size, !self.back.is_empty(), self.view_mode, dispatch_n) {
            let label = match control {
                Control::Back => tr("ui.flow.back"),
                Control::DispatchOrder => {
                    tr_args("ui.vault.dispatch.btn_n", &[("n", &dispatch_n.to_string())])
                }
                Control::ChainCraft => tr("ui.chain.btn"),
                Control::ViewMode => tr(if self.view_mode == ViewMode::Tree {
                    "ui.flow.view_bom"
                } else {
                    "ui.flow.view_tree"
                }),
                Control::ReuseHeld => tr(if self.reuse_held {
                    "ui.flow.reuse_on"
                } else {
                    "ui.flow.reuse_off"
                }),
                Control::Fewer => "−".into(),
                Control::More => "+".into(),
                Control::All => tr(if self.all {
                    "ui.flow.collapse"
                } else {
                    "ui.flow.expand"
                }),
                Control::Fit => tr("ui.flow.fit"),
                Control::Close => "×".into(),
            };
            button(
                out,
                r,
                &label,
                r.contains(self.pointer.0, self.pointer.1),
                true,
            );
        }
    }
}
