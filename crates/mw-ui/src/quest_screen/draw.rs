//! 任务书窗口的外框、顶栏、章节栏和搜索结果。

use mw_items::ItemRegistry;

use super::geom::{Layout, ROW};
use super::QuestScreen;
use crate::bookmark_rail::truncate_text;
use crate::draw::{Align, Color, DrawList, Rect};
use crate::i18n::{tr, tr_args};
use crate::measure::FallbackMeasure;
use crate::theme::*;
use crate::tokens::Breakpoint;
use crate::widgets::{button, panel, search_field};

impl QuestScreen {
    pub(crate) fn draw(&self, items: &ItemRegistry, out: &mut DrawList) {
        let layout = self.layout();
        out.fill(Rect::new(0.0, 0.0, self.size.0, self.size.1), SCRIM);
        panel(out, layout.window, "");
        out.text(
            layout.side.x,
            layout.search.y + 5.0,
            tr("ui.quest.title"),
            TITLE_SIZE,
            ACCENT,
            Align::Left,
        );
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        search_field(
            out,
            layout.search,
            &self.search.query,
            &tr("ui.quest.search"),
            self.search.focused,
            hover(layout.search),
            &FallbackMeasure,
            Breakpoint::Standard,
        );
        let claimable: usize = self.marks.chapters.iter().map(|t| t.claimable).sum();
        let label = if claimable > 0 {
            tr_args("ui.quest.claim_all_n", &[("n", &claimable.to_string())])
        } else {
            tr("ui.quest.claim_all")
        };
        button(
            out,
            layout.claim_all,
            &label,
            hover(layout.claim_all),
            claimable > 0,
        );
        if self.editable {
            button(
                out,
                layout.edit,
                &tr(if self.editor.on {
                    "ui.quest.edit.done"
                } else {
                    "ui.quest.edit"
                }),
                hover(layout.edit),
                true,
            );
        }
        button(out, layout.close, "×", hover(layout.close), true);
        if self.search.active() {
            self.draw_hits(&layout, out);
        } else {
            self.draw_chapters(items, &layout, out);
        }
        self.draw_graph(items, &layout, out);
        if self.editor.on {
            self.draw_editor(items, &layout, out);
            self.draw_picker(out);
        } else {
            self.draw_detail(items, &layout, out);
        }
    }

    fn draw_chapters(&self, items: &ItemRegistry, layout: &Layout, out: &mut DrawList) {
        out.push_clip(layout.side);
        for (i, r, head) in self.chapter_rows(layout) {
            let chapter = &self.model.chapters[i];
            if head {
                out.text(
                    r.x + 2.0,
                    r.y - ROW * 0.75 + 5.0,
                    chapter.group.get(&self.lang),
                    TEXT_SIZE - 1.0,
                    TEXT_DIM,
                    Align::Left,
                );
            }
            let current = i == self.view.chapter;
            let hover = r.contains(self.pointer.0, self.pointer.1);
            out.fill(
                r,
                if current {
                    PANEL_LIGHT
                } else if hover {
                    SLOT_HOVER
                } else {
                    SLOT
                },
            );
            if current {
                out.fill(Rect::new(r.x, r.y, 3.0, r.h), ACCENT);
            }
            if let Some(id) = items.id(&chapter.icon) {
                let icon = Rect::new(r.x + 5.0, r.y + 3.0, r.h - 6.0, r.h - 6.0);
                out.item(icon, id, Color::rgb(items.get(id).color));
            }
            let tally = self.marks.chapters[i];
            let count = format!("{}/{}", tally.done, tally.total);
            let count_w = crate::widgets::text_width(&count) + 8.0;
            out.text(
                r.right() - 5.0,
                r.y + 6.0,
                count,
                TEXT_SIZE - 1.0,
                if tally.total > 0 && tally.done == tally.total {
                    GOOD
                } else {
                    TEXT_DIM
                },
                Align::Right,
            );
            let title = truncate_text(chapter.title.get(&self.lang), r.w - r.h - count_w - 8.0);
            out.text(
                r.x + r.h + 2.0,
                r.y + 6.0,
                title,
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            if tally.claimable > 0 {
                out.fill(Rect::new(r.x + r.h - 6.0, r.y + 2.0, 7.0, 7.0), ENERGY);
            }
        }
        out.pop_clip();
    }

    /// 搜索结果：每条两行，任务名和所在章节。
    pub(crate) fn hit_rows(&self, layout: &Layout) -> Vec<(usize, Rect)> {
        let side = layout.side;
        let h = ROW + 8.0;
        let visible = (side.h / h) as usize;
        self.search
            .hits()
            .iter()
            .skip(self.search.scroll)
            .take(visible)
            .enumerate()
            .map(|(n, &q)| (q, Rect::new(side.x, side.y + n as f32 * h, side.w, h - 2.0)))
            .collect()
    }

    fn draw_hits(&self, layout: &Layout, out: &mut DrawList) {
        if self.search.hits().is_empty() {
            out.text(
                layout.side.x + 4.0,
                layout.side.y + 6.0,
                tr("ui.quest.no_hits"),
                TEXT_SIZE,
                TEXT_DIM,
                Align::Left,
            );
            return;
        }
        for (q, r) in self.hit_rows(layout) {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            out.fill(r, if hover { SLOT_HOVER } else { SLOT });
            let title = self.model.quests[q].title.get(&self.lang);
            out.text(
                r.x + 6.0,
                r.y + 3.0,
                truncate_text(title, r.w - 12.0),
                TEXT_SIZE,
                TEXT,
                Align::Left,
            );
            if let Some(c) = self.model.chapter_of(q) {
                let name = self.model.chapters[c].title.get(&self.lang);
                out.text(
                    r.x + 6.0,
                    r.y + 18.0,
                    truncate_text(name, r.w - 12.0),
                    TEXT_SIZE - 2.0,
                    TEXT_DIM,
                    Align::Left,
                );
            }
        }
    }
}
