//! 算料面板的标题、数量控制与库存对比行。

use mw_items::{ItemRegistry, PlayerInv};

use super::{local, panel_rect, Controls, MAX_COUNT, ROW_HEIGHT, ROW_TOP};
use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::i18n::{item_def_name, tr, tr_args};
use crate::layout_3col::Layout3Col;
use crate::recipe_planner::{summarize_ledger, PlannerRes};
use crate::recipe_window::fluid_name;
use crate::theme::SCRIM;
use crate::tokens::{Radius, FONT_CAPTION, FONT_TITLE};
use crate::ui::{Data, Ui};
use crate::widgets::{button_state, ButtonState};

fn resource_name(items: &ItemRegistry, res: &PlannerRes) -> String {
    match res {
        PlannerRes::Item(key) => items
            .id(key)
            .map_or_else(|| key.clone(), |id| item_def_name(items.get(id))),
        PlannerRes::Fluid(key) => format!("{} (mL)", fluid_name(key)),
    }
}

fn line(out: &mut DrawList, area: Rect, text: String, warn: bool) {
    let tokens = out.look.tokens();
    out.styled_text(
        area.x,
        area.y,
        text,
        FONT_CAPTION,
        FontStyle::Regular,
        Some(area.w),
        if warn {
            tokens.func_danger.fg
        } else {
            tokens.text_primary
        },
        Align::Left,
    );
}

impl Ui {
    pub(crate) fn draw_plan_overlay(
        &self,
        lay: Layout3Col,
        data: &Data,
        player: &PlayerInv,
        out: &mut DrawList,
    ) -> bool {
        if self.draw_plan_panel(data, player, out) {
            return true;
        }
        if let Some(rect) = self.plan_button(lay) {
            self.plan_control(out, rect, local("算料", "Plan"), true);
        }
        false
    }

    fn plan_control(&self, out: &mut DrawList, rect: Rect, label: &str, enabled: bool) {
        button_state(
            out,
            rect,
            label,
            ButtonState {
                enabled,
                hover: rect.contains(self.dock.pointer.0, self.dock.pointer.1),
                ..ButtonState::default()
            },
        );
    }

    fn draw_plan_panel(&self, data: &Data, player: &PlayerInv, out: &mut DrawList) -> bool {
        if !self.plan_panel_visible() {
            return false;
        }
        let plan = self.plan_panel.as_ref().unwrap();
        let pool = self.plan_pool(data, player);
        let mut cached = plan.ledger.borrow_mut();
        if cached.0 != pool {
            let ledger = summarize_ledger(&plan.tree, &pool);
            *cached = (pool, ledger);
        }
        let ledger = &cached.1;
        let name = resource_name(data.items, &plan.tree.nodes[0].res);
        let panel = panel_rect(self.size);
        let controls = Controls::new(panel);
        let tokens = out.look.tokens();
        let radius = Radius::R3.corners();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        out.fill_rounded(panel, radius, tokens.surface_base);
        out.frame_rounded(panel, radius, tokens.border_default, 1.0);
        crate::draw::hint_dialog(out, "recipe-material-plan", panel, &name);
        out.styled_text(
            panel.x + 12.0,
            panel.y + 12.0,
            name,
            FONT_TITLE,
            FontStyle::Semibold,
            Some(panel.w - 24.0),
            tokens.text_primary,
            Align::Left,
        );
        self.plan_control(out, controls.less, "−", plan.count > 1);
        self.plan_control(out, controls.more, "+", plan.count < MAX_COUNT);
        self.plan_control(out, controls.back, &tr("ui.flow.back"), true);
        out.text(
            (controls.less.right() + controls.more.x) / 2.0,
            controls.less.y + 8.0,
            format!("×{}", plan.count),
            FONT_TITLE,
            tokens.text_primary,
            Align::Center,
        );
        let row = |top: f32| Rect::new(panel.x + 12.0, panel.y + top, panel.w - 24.0, ROW_HEIGHT);
        let partial = ledger.has_cycle || plan.tree.nodes.iter().any(|node| node.depth_limited);
        let status = if partial {
            local(
                "配方有循环或达到深度上限，清单不完整",
                "Partial list: recipe cycle or depth limit",
            )
        } else {
            local(
                "按首选或默认配方 · 仅扣原料库存",
                "Preferred or default recipes · raw stock only",
            )
        };
        line(out, row(79.0), status.to_owned(), partial);
        let count = ledger.raw_items.len() + ledger.fluids.len();
        let pages = count.div_ceil(controls.rows).max(1);
        let page = plan.page.min(pages - 1);
        for (i, material) in ledger
            .raw_items
            .iter()
            .chain(&ledger.fluids)
            .skip(page * controls.rows)
            .take(controls.rows)
            .enumerate()
        {
            let missing = material.net_shortage > 0;
            let key = if missing {
                "ui.bom.tip.diff_short"
            } else {
                "ui.bom.tip.diff_ok"
            };
            let text = tr_args(
                key,
                &[
                    ("name", &resource_name(data.items, &material.res)),
                    ("have", &material.have.to_string()),
                    ("need", &material.gross_need.to_string()),
                    ("deficit", &material.net_shortage.to_string()),
                ],
            );
            line(out, row(ROW_TOP + i as f32 * ROW_HEIGHT), text, missing);
        }
        if count == 0 && !partial {
            line(out, row(ROW_TOP), tr("ui.bom.empty"), false);
        }
        if pages > 1 {
            self.plan_control(out, controls.prev, "‹", page > 0);
            self.plan_control(out, controls.next, "›", page + 1 < pages);
            out.text(
                panel.x + panel.w / 2.0,
                controls.prev.y + 8.0,
                format!("{}/{pages}", page + 1),
                FONT_CAPTION,
                tokens.text_primary,
                Align::Center,
            );
        }
        true
    }
}
