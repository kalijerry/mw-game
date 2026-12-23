//! 流程图与扁平 BOM 的总绘制入口：统一设计令牌底面、矢量连线、标准按钮顶栏与悬停上下游高亮。

use mw_items::bom::{BomSummary, IngredientPool};
use mw_items::flow::Res;
use mw_items::ItemRegistry;

use super::bom_list::draw_bom_list;
use super::bom_tip::{draw_bom_tooltip, format_bom_tooltip};
use super::card::{amount, res_name, CardFocus};
use super::chain::{buttons, Control};
use super::layout::{CARD_H, CARD_W};
use super::wire::{draw_wire, hover_neighbors, wire_palette};
use super::{Camera, FlowView, Scene, ViewMode, HEADER};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{tr, tr_args};
use crate::tokens::{FONT_MICRO, FONT_TITLE};
use crate::widgets::{draw_button, tooltip_lines, ButtonOptions, ButtonState, ButtonVariant};

pub(super) fn screen(c: Camera, r: Rect) -> Rect {
    Rect::new(
        c.x + r.x * c.zoom,
        c.y + r.y * c.zoom,
        r.w * c.zoom,
        r.h * c.zoom,
    )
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
        let tokens = out.look.tokens();
        let bom = self.bom_summary(reg, pool);
        let stock = |r: &Res| {
            self.book
                .id(r)
                .map_or(0, |id| pool.total(self.book.res_key(id)))
        };
        let s = self.scene_from_graph(self.graph_with_stock(&stock));
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, self.size.1),
            tokens.surface_recessed,
        );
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
        let neighbors = hover_neighbors(&s.layout.wires, hover);
        let palette = wire_palette(tokens);
        let vis =
            |r: Rect| r.right() > 0.0 && r.x < self.size.0 && r.bottom() > 0.0 && r.y < self.size.1;
        for w in &s.layout.wires {
            let base = palette[w.from % palette.len()];
            let (col, emph) = match hover {
                Some(h) if w.from == h || w.to == h => (base, true),
                Some(_) => (base.with_alpha(48), false),
                None => (base.with_alpha(215), false),
            };
            draw_wire(out, s.camera, w, col, emph);
        }
        for &(at, r) in &s.layout.cards {
            if !vis(screen(s.camera, Rect::new(r.x, r.y, CARD_W, CARD_H))) {
                continue;
            }
            let focus = match hover {
                None => CardFocus::Normal,
                Some(h) if h == at => CardFocus::Hovered,
                Some(_) if neighbors.contains(&at) => CardFocus::Related,
                Some(_) => CardFocus::Dimmed,
            };
            self.card(out, reg, &s, &bom, pool, at, r, focus);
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
        let tokens = out.look.tokens();
        out.fill(
            Rect::new(0.0, 0.0, self.size.0, HEADER),
            tokens.surface_console,
        );
        out.fill(
            Rect::new(0.0, HEADER - 1.0, self.size.0, 1.0),
            tokens.border_subtle,
        );
        let res = self.book.res(self.target);
        let name = res_name(reg, res);
        let n = amount(res, self.count);
        let title = tr_args("ui.flow.title", &[("name", &name), ("n", &n)]);
        out.styled_text(
            10.0,
            6.0,
            title,
            FONT_TITLE,
            FontStyle::Semibold,
            Some((self.size.0 * 0.4).max(120.0)),
            tokens.text_primary,
            Align::Left,
        );
        let steps = s
            .graph
            .nodes
            .iter()
            .filter(|n| n.step.is_some())
            .count()
            .to_string();
        let hint = tr_args("ui.flow.hint", &[("steps", &steps)]);
        out.styled_text(
            10.0,
            26.0,
            hint,
            FONT_MICRO,
            FontStyle::Regular,
            Some((self.size.0 * 0.45).max(120.0)),
            tokens.text_secondary,
            Align::Left,
        );
        for (control, r) in buttons(self.size, !self.back.is_empty(), self.view_mode, dispatch_n) {
            let (label, variant, active) = match control {
                Control::Back => (tr("ui.flow.back"), ButtonVariant::Ghost, false),
                Control::DispatchOrder => (
                    tr_args("ui.vault.dispatch.btn_n", &[("n", &dispatch_n.to_string())]),
                    ButtonVariant::Primary,
                    true,
                ),
                Control::ChainCraft => (tr("ui.chain.btn"), ButtonVariant::Primary, false),
                Control::ViewMode => (
                    tr(if self.view_mode == ViewMode::Tree {
                        "ui.flow.view_bom"
                    } else {
                        "ui.flow.view_tree"
                    }),
                    ButtonVariant::Secondary,
                    self.view_mode == ViewMode::FlatBom,
                ),
                Control::ReuseHeld => (
                    tr(if self.reuse_held {
                        "ui.flow.reuse_on"
                    } else {
                        "ui.flow.reuse_off"
                    }),
                    ButtonVariant::Secondary,
                    self.reuse_held,
                ),
                Control::Fewer => ("−".into(), ButtonVariant::Secondary, false),
                Control::More => ("+".into(), ButtonVariant::Secondary, false),
                Control::All => (
                    tr(if self.all {
                        "ui.flow.collapse"
                    } else {
                        "ui.flow.expand"
                    }),
                    ButtonVariant::Secondary,
                    self.all,
                ),
                Control::Fit => (tr("ui.flow.fit"), ButtonVariant::Secondary, false),
                Control::Close => ("×".into(), ButtonVariant::Ghost, false),
            };
            draw_button(
                out,
                r,
                &label,
                &ButtonOptions {
                    variant,
                    state: ButtonState {
                        hover: r.contains(self.pointer.0, self.pointer.1),
                        active,
                        ..ButtonState::default()
                    },
                    ..ButtonOptions::default()
                },
            );
        }
    }
}
