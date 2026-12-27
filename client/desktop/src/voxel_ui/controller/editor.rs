//! 保留完整输入。超长粘贴只提供复制和清空，避免排版整段超限草稿。
use super::tr;
use egui::{Id, TextBuffer, TextEdit, Ui};
use std::ops::Range;

// 仅限制排版工作量，留出一倍余量让临界超限文本仍可直接修改。
const LAYOUT_BYTES: usize = 2 * mw_program::MAX_TEXT;

struct Draft {
    visible: String,
    overflow: Option<String>,
}

impl TextBuffer for Draft {
    fn is_mutable(&self) -> bool {
        true
    }

    fn as_str(&self) -> &str {
        &self.visible
    }

    fn insert_text(&mut self, text: &str, at: usize) -> usize {
        if self.visible.len() + text.len() <= LAYOUT_BYTES {
            return self.visible.insert_text(text, at);
        }
        // 由编辑框先处理选区删除，保留插入点两侧的原文。
        let mut full = self.visible.clone();
        full.insert_text(text, at);
        self.overflow = Some(full);
        0
    }

    fn delete_char_range(&mut self, range: Range<usize>) {
        self.visible.delete_char_range(range);
    }

    fn type_id(&self) -> std::any::TypeId {
        std::any::TypeId::of::<Self>()
    }
}

pub(super) fn edit(ui: &mut Ui, id: Id, text: &mut String, program: bool) -> bool {
    if text.len() > LAYOUT_BYTES {
        ui.label(tr("ui.controller.long_draft"));
        if ui.button(tr("ui.controller.copy")).clicked() {
            ui.ctx().copy_text(text.clone());
        }
        if ui.button(tr("ui.controller.clear")).clicked() {
            text.clear();
            return true;
        }
        return false;
    }
    let mut draft = Draft {
        visible: std::mem::take(text),
        overflow: None,
    };
    let widget = if program {
        TextEdit::multiline(&mut draft)
            .code_editor()
            .desired_rows(11)
            .desired_width(f32::INFINITY)
    } else {
        TextEdit::singleline(&mut draft)
            .hint_text(tr("ui.controller.name_hint"))
            .desired_width(156.0)
    };
    let response = ui.add(widget.id(id));
    if let Some(full) = draft.overflow {
        *text = full;
        response.surrender_focus();
        return true;
    }
    *text = draft.visible;
    response.changed()
}
