//! 章节栏：按分组收放的下拉列表。

use mw_items::ItemRegistry;

use super::geom::{Layout, ROW};
use super::{model::Tally, QuestScreen};
use crate::action::UiAction;
use crate::bookmark_rail::truncate_text;
use crate::draw::{Align, Color, DrawList, IconKind, Rect};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 章节栏里的一行。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SideRow {
    /// 分组标题，带上组里第一个章节的下标。
    Group { first: usize, open: bool },
    /// 一个章节。
    Chapter(usize),
}

impl QuestScreen {
    /// 分组的稳定名字，换语言不变。
    fn group_key(&self, chapter: usize) -> &str {
        self.model.chapters[chapter].group.get("zh")
    }

    fn is_open(&self, chapter: usize) -> bool {
        let key = self.group_key(chapter);
        match &self.view.open_groups {
            _ if key.is_empty() => true,
            Some(open) => open.iter().any(|g| g == key),
            None => {
                self.view.chapter < self.model.chapters.len()
                    && self.group_key(self.view.chapter) == key
            }
        }
    }

    /// 跳到某一章时把它所在的组打开。
    pub(super) fn reveal(&mut self, chapter: usize) {
        if chapter >= self.model.chapters.len() || self.is_open(chapter) {
            return;
        }
        let key = self.group_key(chapter).to_owned();
        if let Some(open) = &mut self.view.open_groups {
            open.push(key);
        }
    }

    fn toggle_group(&mut self, chapter: usize) {
        let key = self.group_key(chapter).to_owned();
        let current = (self.view.chapter < self.model.chapters.len())
            .then(|| self.group_key(self.view.chapter).to_owned());
        let open = self
            .view
            .open_groups
            .get_or_insert_with(|| current.into_iter().collect());
        match open.iter().position(|g| *g == key) {
            Some(at) => {
                open.remove(at);
            }
            None => open.push(key),
        }
        let max = self.side_overflow();
        self.view.chapter_scroll = self.view.chapter_scroll.min(max);
    }

    /// 全部行和各自离栏顶的距离（不计滚动）。
    fn all_rows(&self) -> Vec<(SideRow, f32)> {
        let mut y = 0.0;
        let mut group = None;
        let mut rows = Vec::new();
        for (i, c) in self.model.chapters.iter().enumerate() {
            let g = c.group.get("zh");
            let open = self.is_open(i);
            if !g.is_empty() && group != Some(g) {
                rows.push((SideRow::Group { first: i, open }, y));
                y += ROW;
            }
            group = Some(g);
            if open {
                rows.push((SideRow::Chapter(i), y));
                y += ROW;
            }
        }
        rows
    }

    /// 看得见的行。
    pub(crate) fn side_rows(&self, layout: &Layout) -> Vec<(SideRow, Rect)> {
        let side = layout.side;
        self.all_rows()
            .into_iter()
            .map(|(row, y)| {
                let y = side.y + y - self.view.chapter_scroll;
                (row, Rect::new(side.x, y, side.w, ROW - 2.0))
            })
            .filter(|(_, r)| r.bottom() > side.y && r.y < side.bottom())
            .collect()
    }

    /// 章节栏内容比栏高出多少。
    pub(crate) fn side_overflow(&self) -> f32 {
        let h = self.all_rows().last().map_or(0.0, |(_, y)| y + ROW);
        (h - self.layout().side.h).max(0.0)
    }

    /// 点章节栏：组标题收放，章节切换。展开状态变了要让宿主存设置。
    pub(super) fn press_chapters(&mut self, layout: &Layout) -> Vec<UiAction> {
        let (x, y) = self.pointer;
        if !layout.side.contains(x, y) {
            return Vec::new();
        }
        let rows = self.side_rows(layout);
        match rows.into_iter().find(|(_, r)| r.contains(x, y)) {
            Some((SideRow::Group { first, .. }, _)) => {
                self.sounds.push(UiSound::Tab);
                self.toggle_group(first);
                vec![UiAction::QuestTracked]
            }
            Some((SideRow::Chapter(c), _)) => {
                self.sounds.push(UiSound::Tab);
                self.show_chapter(c);
                Vec::new()
            }
            None => Vec::new(),
        }
    }

    /// 一个分组里各章加起来的完成数。
    fn group_tally(&self, first: usize) -> Tally {
        let key = self.group_key(first);
        let mut sum = Tally::default();
        for (i, t) in self.marks.chapters.iter().enumerate() {
            if self.group_key(i) == key {
                sum.done += t.done;
                sum.total += t.total;
                sum.claimable += t.claimable;
            }
        }
        sum
    }

    pub(super) fn draw_chapters(&self, items: &ItemRegistry, layout: &Layout, out: &mut DrawList) {
        out.push_clip(layout.side);
        for (row, r) in self.side_rows(layout) {
            let hover = r.contains(self.pointer.0, self.pointer.1);
            match row {
                SideRow::Group { first, open } => {
                    out.fill(r, if hover { SLOT_HOVER } else { PANEL_LIGHT });
                    let fold = if open {
                        IconKind::ArrowDown
                    } else {
                        IconKind::ArrowRight
                    };
                    out.icon(Rect::new(r.x + 4.0, r.y + 6.0, 12.0, 12.0), fold, TEXT_DIM);
                    let name = self.model.chapters[first].group.get(&self.lang);
                    let tally = self.group_tally(first);
                    draw_row_text(out, r, 20.0, name, tally, TITLE_SIZE - 3.0);
                }
                SideRow::Chapter(i) => {
                    let current = i == self.view.chapter;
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
                    let chapter = &self.model.chapters[i];
                    if let Some(id) = items.id(&chapter.icon) {
                        let icon = Rect::new(r.x + 8.0, r.y + 3.0, r.h - 6.0, r.h - 6.0);
                        out.item(icon, id, Color::rgb(items.get(id).color));
                    }
                    let title =
                        short_title(chapter.title.get(&self.lang), chapter.group.get(&self.lang));
                    draw_row_text(out, r, r.h + 6.0, title, self.marks.chapters[i], TEXT_SIZE);
                }
            }
        }
        out.pop_clip();
    }
}

/// 章节名开头重复了组名时省掉，例如“电气时代”组里的“电气时代：铝”。
fn short_title<'a>(title: &'a str, group: &str) -> &'a str {
    title
        .strip_prefix(group)
        .and_then(|rest| rest.strip_prefix('：').or_else(|| rest.strip_prefix(": ")))
        .filter(|rest| !group.is_empty() && !rest.is_empty())
        .unwrap_or(title)
}

/// 一行的名字、右侧完成数和可领奖励的黄点。
fn draw_row_text(out: &mut DrawList, r: Rect, indent: f32, name: &str, tally: Tally, size: f32) {
    let count = format!("{}/{}", tally.done, tally.total);
    let count_w = crate::widgets::text_width(&count) + 8.0;
    let full = tally.total > 0 && tally.done == tally.total;
    out.text(
        r.right() - 5.0,
        r.y + 6.0,
        count,
        TEXT_SIZE - 1.0,
        if full { GOOD } else { TEXT_DIM },
        Align::Right,
    );
    let name = truncate_text(name, r.w - indent - count_w - 8.0);
    out.text(r.x + indent, r.y + 6.0, name, size, TEXT, Align::Left);
    if tally.claimable > 0 {
        out.fill(Rect::new(r.x + indent - 8.0, r.y + 2.0, 7.0, 7.0), ENERGY);
    }
}
