//! 节点图：只画画布里看得见的连线和节点。
//!
//! 中心节点是大圆带两圈，分叉和汇合是圆角方块，其余是小圆。自动排版时只常画生成树
//! 和不挡别人的短连线，指着或选中一个任务时把它的连线全部点亮。

use mw_items::{ItemId, ItemRegistry};
use mw_quest::QuestState;

use super::geom::Layout;
use super::layout::Kind;
use super::model::Mark;
use super::text::task_item;
use super::QuestScreen;
use crate::draw::{Align, Color, Corners, DrawList, Rect};
use crate::theme::*;

impl QuestScreen {
    /// 节点上画哪个物品：任务写的图标，否则条件里第一个物品，再否则本章的图标。
    pub(crate) fn icon_of(&self, items: &ItemRegistry, quest: usize) -> Option<ItemId> {
        let q = &self.model.quests[quest];
        items
            .id(&q.icon)
            .or_else(|| q.tasks.iter().find_map(|t| task_item(items, t)))
            // 实在没有可画的，用本章的图标。
            .or_else(|| items.id(&self.model.chapters[self.model.chapter_of(quest)?].icon))
    }

    /// 再点一下这个节点会查哪件物品的配方：只算选中着的，章节图标这种代用的不算。
    pub(crate) fn lookup_on_click(&self, items: &ItemRegistry, quest: usize) -> Option<ItemId> {
        if self.editor.on || self.view.selected != Some(quest) {
            return None;
        }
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
        self.draw_halo(layout, out);
        let hover = self.node_at(layout, self.pointer);
        self.draw_edges(layout, hover, out);
        for &i in &view.quests {
            let mark = self.marks.quests[i];
            let r = self.node(layout, i);
            if mark.concealed || canvas.intersect(r.inset(-8.0)).is_none() {
                continue;
            }
            self.draw_node(items, i, mark, hover == Some(i), r, out);
        }
        if let Some(i) = hover.filter(|_| self.drag.is_none_or(|d| !d.moved)) {
            let title = self.model.quests[i].title.get(&self.lang);
            let again = crate::i18n::tr("ui.quest.click_again");
            let mut lines = vec![title];
            if self.lookup_on_click(items, i).is_some() {
                lines.push(&again);
            }
            out.pop_clip();
            crate::widgets::tooltip_lines(out, &lines, self.pointer.0, self.pointer.1, self.size);
            return;
        }
        out.pop_clip();
    }

    /// 中心节点背后的几层淡光。
    fn draw_halo(&self, layout: &Layout, out: &mut DrawList) {
        let Some(view) = self.model.views.get(self.view.chapter) else {
            return;
        };
        let core = view
            .quests
            .iter()
            .copied()
            .find(|&i| self.kind(i) == Kind::Core);
        let Some(core) = core.filter(|&i| !self.by_hand(i)) else {
            return;
        };
        let r = self.node(layout, core);
        for grow in [2.6, 1.7, 0.9] {
            let big = r.inset(-r.w * grow);
            out.fill_rounded(big, Corners::all(big.w / 2.0), Color(0xe0, 0x88, 0x3a, 9));
        }
    }

    /// 这条连线常不常画：树上的总画；其余的只画短而且不从别的节点上穿过去的。
    fn quiet_edge(&self, from: usize, to: usize) -> Option<bool> {
        if self.by_hand(from) {
            return Some(true);
        }
        let (placed, a) = self.model.placed(from)?;
        let (_, b) = self.model.placed(to)?;
        if placed.tree.contains(&(a, b)) {
            return Some(true);
        }
        let (p, q) = (placed.pos[a], placed.pos[b]);
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let len = dx.hypot(dy);
        let clear = placed.pos.iter().enumerate().all(|(k, m)| {
            let along = ((m.0 - p.0) * dx + (m.1 - p.1) * dy) / (len * len);
            let off = ((m.0 - p.0) * dy - (m.1 - p.1) * dx).abs() / len;
            k == a || k == b || !(0.0..=1.0).contains(&along) || off > 0.5
        });
        (len < 3.5 && clear).then_some(false)
    }

    fn draw_edges(&self, layout: &Layout, hover: Option<usize>, out: &mut DrawList) {
        let Some(view) = self.model.views.get(self.view.chapter) else {
            return;
        };
        let canvas = layout.canvas;
        let zoom = self.view.zoom;
        let lit = hover.or(self.view.selected);
        // 点亮的连线最后画，压在别的线上面。
        for top in [false, true] {
            for &(from, to) in &view.edges {
                let touches = lit == Some(from) || lit == Some(to);
                if touches != top
                    || self.marks.quests[to].concealed
                    || self.marks.quests[from].concealed
                {
                    continue;
                }
                let main = match self.quiet_edge(from, to) {
                    Some(main) => main,
                    None if top => false,
                    None => continue,
                };
                let a = self.screen(layout, self.spot(from));
                let b = self.screen(layout, self.spot(to));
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
                let (color, width) = if top {
                    (if done { GOOD } else { ACCENT }, 3.0)
                } else if done {
                    (GOOD, 2.5)
                } else if main {
                    (Color::rgb(0x596673), 2.5)
                } else {
                    (Color::rgb(0x2c3742), 1.5)
                };
                out.polyline(
                    vec![[a.0, a.1], [b.0, b.1]],
                    color,
                    (width * zoom).max(1.0),
                    false,
                );
            }
        }
    }

    fn draw_node(
        &self,
        items: &ItemRegistry,
        i: usize,
        mark: Mark,
        hover: bool,
        r: Rect,
        out: &mut DrawList,
    ) {
        let kind = self.kind(i);
        let round = |r: Rect| {
            Corners::all(match kind {
                Kind::Hub => r.w * 0.22,
                Kind::Core | Kind::Leaf => r.w / 2.0,
            })
        };
        let locked = mark.state == QuestState::Locked;
        let (border, width, fill) = if mark.claimable {
            (ENERGY, 3.0, Color::rgb(0x4a4020))
        } else if mark.state == QuestState::Done {
            (GOOD, 3.0, Color::rgb(0x1f3a2a))
        } else if mark.state == QuestState::Open {
            (ACCENT, 2.5, PANEL)
        } else {
            (Color::rgb(0x52646f), 1.5, Color::rgb(0x1a242c))
        };
        if !locked {
            let glow = r.inset(-4.0);
            out.fill_rounded(glow, round(glow), Color(border.0, border.1, border.2, 45));
        }
        if kind == Kind::Core {
            let ring = r.inset(-7.0);
            out.frame_rounded(ring, round(ring), border, 1.5);
        }
        out.fill_rounded(r, round(r), if hover { SLOT_HOVER } else { fill });
        let icon = r.inset(r.w * 0.19);
        match self.icon_of(items, i) {
            Some(id) => out.item(icon, id, Color::rgb(items.get(id).color)),
            None => out.text(
                r.x + r.w / 2.0,
                r.y + (r.h - TEXT_SIZE) / 2.0,
                "?",
                TEXT_SIZE,
                TEXT,
                Align::Center,
            ),
        }
        if locked {
            out.fill_rounded(r, round(r), Color(22, 31, 38, 80));
        }
        out.frame_rounded(r, round(r), border, width);
        if self.view.selected == Some(i) {
            let pick = r.inset(-4.0);
            out.frame_rounded(pick, round(pick), TEXT, 2.0);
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
}
