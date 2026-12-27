//! 画编辑面板。

use mw_items::ItemRegistry;

use super::super::geom::Layout;
use super::QuestScreen;
use crate::draw::{Align, DrawList, Rect};
use crate::theme::*;
use crate::widgets::{button, text_field, text_width};

impl QuestScreen {
    pub(crate) fn draw_editor(&self, items: &ItemRegistry, layout: &Layout, out: &mut DrawList) {
        let d = layout.detail;
        out.fill(d, PANEL);
        out.frame(d, ACCENT, 2.0);
        let body = Self::detail_body(layout);
        out.push_clip(body);
        let hover = |r: Rect| r.contains(self.pointer.0, self.pointer.1);
        for line in self.editor_lines(items, layout).0 {
            let r = line.rect;
            if body.intersect(r).is_none() {
                continue;
            }
            if let Some(field) = line.field {
                let typed = self.editor.field.as_ref().filter(|f| f.0 == field);
                let text = typed.map_or(line.text.as_str(), |f| f.1.as_str());
                let shown = tail(text, r.w - 16.0, typed.is_some());
                text_field(out, r, &shown, "", typed.is_some(), hover(r));
                continue;
            }
            if !line.text.is_empty() {
                let used: f32 = line.buttons.iter().map(|b| b.rect.w + 2.0).sum();
                let text = crate::bookmark_rail::truncate_text(&line.text, r.w - used - 4.0);
                let color = if line.head { TEXT_DIM } else { TEXT };
                out.text(r.x + 2.0, r.y + 5.0, text, TEXT_SIZE, color, Align::Left);
            }
            for b in line.buttons {
                button(out, b.rect, &b.label, hover(b.rect), b.on);
            }
        }
        out.pop_clip();
    }
}

/// 放不下时：打字中看结尾，平时看开头。
fn tail(text: &str, width: f32, typing: bool) -> String {
    if text_width(text) <= width {
        return text.to_owned();
    }
    if !typing {
        return crate::bookmark_rail::truncate_text(text, width).to_string();
    }
    let mut chars: Vec<char> = text.chars().collect();
    while !chars.is_empty() && text_width(&chars.iter().collect::<String>()) > width {
        chars.remove(0);
    }
    chars.into_iter().collect()
}
