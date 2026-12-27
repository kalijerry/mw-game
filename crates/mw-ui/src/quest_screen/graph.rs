//! 节点图：只画画布里看得见的连线和节点。

use mw_items::{ItemId, ItemRegistry};
use mw_quest::QuestState;

use super::geom::Layout;
use super::text::task_item;
use super::QuestScreen;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::theme::*;

impl QuestScreen {
    /// 节点上画哪个物品：任务写的图标，否则条件里第一个物品。
    pub(crate) fn icon_of(&self, items: &ItemRegistry, quest: usize) -> Option<ItemId> {
        let q = &self.model.quests[quest];
        items
            .id(&q.icon)
            .or_else(|| q.tasks.iter().find_map(|t| task_item(items, t)))
    }

    pub(crate) fn draw_graph(&self, items: &ItemRegistry, layout: &Layout, out: &mut DrawList) {
        let canvas = layout.canvas;
        out.fill(canvas, SLOT);
        let Some(view) = self.model.views.get(self.view.chapter) else {
            return;
        };
        out.push_clip(canvas);
        let zoom = self.view.zoom;
        for &(from, to) in &view.edges {
            if self.marks.quests[to].concealed || self.marks.quests[from].concealed {
                continue;
            }
            let a = self.screen(layout, super::geom::at(self.model.quests[from].pos));
            let b = self.screen(layout, super::geom::at(self.model.quests[to].pos));
            let span = Rect::new(
                a.0.min(b.0) - 2.0,
                a.1.min(b.1) - 2.0,
                (a.0 - b.0).abs() + 4.0,
                (a.1 - b.1).abs() + 4.0,
            );
            if canvas.intersect(span).is_none() {
                continue;
            }
            let done = self.progress.rounds(&self.model.quests[from].id) > 0;
            out.polyline(
                vec![[a.0, a.1], [b.0, b.1]],
                if done { GOOD } else { Color::rgb(0x565a63) },
                (2.5 * zoom).max(1.0),
                false,
            );
        }
        let hover = self.node_at(layout, self.pointer);
        for &i in &view.quests {
            let mark = self.marks.quests[i];
            let r = self.node(layout, i);
            if mark.concealed || canvas.intersect(r).is_none() {
                continue;
            }
            let (border, width) = if mark.claimable {
                (ENERGY, 3.0)
            } else if mark.state == QuestState::Done {
                (GOOD, 3.0)
            } else if mark.state == QuestState::Open {
                (ACCENT, 2.0)
            } else {
                (PANEL_LIGHT, 1.0)
            };
            out.fill(r, if hover == Some(i) { SLOT_HOVER } else { PANEL });
            match self.icon_of(items, i) {
                Some(id) => out.item(r.inset(r.w * 0.14), id, Color::rgb(items.get(id).color)),
                None => out.text(
                    r.x + r.w / 2.0,
                    r.y + (r.h - TEXT_SIZE) / 2.0,
                    "?",
                    TEXT_SIZE,
                    TEXT,
                    Align::Center,
                ),
            }
            if mark.state == QuestState::Locked {
                out.fill(r, Color(40, 42, 48, 150));
            }
            out.frame(r, border, width);
            if self.view.selected == Some(i) {
                out.frame(r.inset(-3.0), TEXT, 2.0);
            }
            // 右上角：黄点表示有奖励可领，对勾表示已完成。
            let badge = Rect::new(r.right() - 8.0, r.y - 3.0, 11.0, 11.0);
            if mark.claimable {
                out.fill(badge, ENERGY);
                out.frame(badge, PANEL_EDGE, 1.0);
            } else if mark.state == QuestState::Done {
                out.fill(badge, GOOD);
                out.plain_text(badge.x + 5.5, badge.y, "✓", 10.0, PANEL_EDGE, Align::Center);
            }
        }
        if let Some(i) = hover.filter(|_| self.drag.is_none_or(|d| !d.moved)) {
            let title = self.model.quests[i].title.get(&self.lang);
            out.pop_clip();
            crate::widgets::tooltip_lines(out, &[title], self.pointer.0, self.pointer.1, self.size);
            return;
        }
        out.pop_clip();
    }
}
