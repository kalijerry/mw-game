//! 屏幕边上的任务追踪条：最多三条，列出没做完的条件。

use mw_items::ItemRegistry;
use mw_quest::QuestState;

use super::text::{task_label, wrap};
use super::QuestScreen;
use crate::bookmark_rail::truncate_text;
use crate::draw::{Align, DrawList, Rect};
use crate::i18n::tr;
use crate::theme::*;
use crate::widgets::text_width;

const WIDTH: f32 = 200.0;
const LINE: f32 = 15.0;

struct Line {
    text: String,
    side: String,
    title: bool,
}

impl QuestScreen {
    fn tracker_lines(&self, items: &ItemRegistry) -> Vec<Line> {
        let mut lines = Vec::new();
        for id in &self.tracked {
            let Some(i) = self.model.index(id) else {
                continue;
            };
            let q = &self.model.quests[i];
            let mark = self.marks.quests[i];
            if mark.concealed {
                continue;
            }
            let title = |text: &str| Line {
                text: text.to_owned(),
                side: String::new(),
                title: true,
            };
            let plain = |text: String, side: String| Line {
                text,
                side,
                title: false,
            };
            for part in wrap(q.title.get(&self.lang), WIDTH - 12.0) {
                lines.push(title(&part));
            }
            if mark.state == QuestState::Done {
                lines.push(plain(tr("ui.quest.state.done"), "✓".into()));
                continue;
            }
            for t in &q.tasks {
                let have = self.progress.count(q, t);
                if have < t.target() {
                    let side = format!("{have}/{}", t.target());
                    lines.push(plain(task_label(items, t), side));
                }
            }
        }
        lines
    }

    /// 画在 `avoid` 之外的右上角，返回占用的外框。
    pub(crate) fn draw_tracker(
        &self,
        items: &ItemRegistry,
        size: (f32, f32),
        survival: bool,
        avoid: &[Rect],
        out: &mut DrawList,
    ) -> Option<Rect> {
        let lines = self.tracker_lines(items);
        if lines.is_empty() {
            return None;
        }
        let h = 8.0 + LINE * lines.len() as f32;
        let area = crate::hud_tracker::place_tracker(size, WIDTH, h, survival, avoid)?;
        out.skin("panel_hud", area, |out| {
            out.fill(area, PANEL.with_alpha(190));
        });
        out.push_clip(area);
        for (n, line) in lines.into_iter().enumerate() {
            let y = area.y + 4.0 + LINE * n as f32;
            let color = if line.title { ACCENT } else { TEXT };
            let side_w = text_width(&line.side) + 6.0;
            let x = area.x + if line.title { 6.0 } else { 12.0 };
            let text = truncate_text(&line.text, area.right() - x - side_w);
            out.text(x, y, text, TEXT_SIZE, color, Align::Left);
            out.text(
                area.right() - 6.0,
                y,
                line.side,
                TEXT_SIZE,
                TEXT_DIM,
                Align::Right,
            );
        }
        out.pop_clip();
        Some(area)
    }
}
