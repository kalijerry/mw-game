//! 在编辑器删除选区、排版和记录撤销历史之前，整次拒绝过大的输入。

use super::{tr_args, Panel, MAX_SOURCE};
use egui::{text_edit::TextEditState, Event, Id, ImeEvent, Key};

/// 保留旧编辑框 4096 个字符全为四字节时的草稿容量。保存仍按完整命令检查。
const DRAFT_BYTES: usize = MAX_SOURCE * char::MAX.len_utf8();

fn insertion(event: &Event) -> Option<usize> {
    match event {
        Event::Paste(s) | Event::Text(s) => Some(s.len()),
        Event::Ime(ImeEvent::Preedit(s) | ImeEvent::Commit(s)) => Some(s.len()),
        Event::Key {
            key: Key::Enter | Key::Tab,
            pressed: true,
            ..
        } => Some(1),
        _ => None,
    }
}

impl Panel {
    pub(super) fn editor(&mut self, ui: &mut egui::Ui) {
        let id = Id::new("filter_script_source");
        if self.history_peak.is_none() {
            // 同一个窗口标识重复使用，不能让撤销或输入法状态跨越两次打开。
            TextEditState::default().store(ui.ctx(), id);
            self.history_peak = Some(self.text.len());
        }
        let rejected = self.reject_large_input(ui, id);
        let response = ui.add(
            egui::TextEdit::multiline(&mut self.text)
                .code_editor()
                .id(id)
                .desired_rows(13)
                .desired_width(f32::INFINITY),
        );
        let peak = self.history_peak.get_or_insert(0);
        *peak = (*peak).max(self.text.len());
        if rejected {
            self.message = Some(tr_args(
                "ui.script.draft_limit",
                &[("limit", &DRAFT_BYTES.to_string())],
            ));
        } else if response.changed() {
            self.message = None;
        }
    }

    fn reject_large_input(&self, ui: &egui::Ui, id: Id) -> bool {
        if !ui.memory(|m| m.has_focus(id)) {
            return false;
        }
        let mut incoming = 0_usize;
        let mut use_selection = true;
        let mut history = false;
        ui.input(|i| {
            for event in &i.events {
                if let Some(bytes) = insertion(event) {
                    incoming = incoming.saturating_add(bytes);
                } else if let Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } = event
                {
                    // 同帧先移动光标时不能预扣旧选区。撤销还可能换回更长的稿件。
                    use_selection &= incoming > 0 || (*key == Key::V && modifiers.command);
                    history |= modifiers.command && matches!(key, Key::Z | Key::Y);
                }
            }
        });
        if incoming == 0 {
            return false;
        }
        let current = if history {
            self.history_peak.unwrap_or_default()
        } else {
            self.text.len()
        };
        let total = current.saturating_add(incoming);
        if total <= DRAFT_BYTES {
            return false;
        }
        if !history && use_selection {
            let selected = TextEditState::load(ui.ctx(), id)
                .and_then(|state| state.cursor.char_range())
                .map_or(0, |range| range.slice_str(&self.text).len());
            if total - selected <= DRAFT_BYTES {
                return false;
            }
        }

        // 同帧输入作为一批，避免拆分粘贴或只留下输入法的部分组合文本。
        ui.input_mut(|i| i.events.retain(|event| insertion(event).is_none()));
        true
    }
}

#[cfg(test)]
mod tests;
