//! 从 `manage` 拆出：`event`、`click`。

use super::*;

impl WorldManager {
    /// 处理事件，返回 `(动作列表, 是否退出世界管理页)`。
    pub(in super::super) fn event(
        &mut self,
        ev: &UiEvent,
        reduced: bool,
    ) -> (Vec<TitleAction>, bool) {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
        }
        // 删除确认走标准模态确认框（默认焦点在取消，直接回车不误删且保持弹窗可见）。
        if matches!(self.prompt, Prompt::DeleteConfirm) {
            if matches!(ev, UiEvent::Key(Key::Enter))
                && self.delete_modal.focus == crate::widgets::ModalFocus::Cancel
            {
                self.sounds.push(UiSound::Denied);
                return (vec![], false);
            }
            let (title, body, cancel, confirm) = self.delete_spec_strings();
            let spec = ModalSpec {
                title: &title,
                body: &body,
                cancel_label: &cancel,
                confirm_label: &confirm,
                tone: ModalTone::Danger,
                breakpoint: self.breakpoint(),
            };
            let vp = Rect::new(0.0, 0.0, self.size.0, self.size.1);
            let (outcome, sound) = self.delete_modal.handle_event(vp, &spec, self.pointer, ev);
            if let Some(s) = sound {
                self.sounds.push(s);
            }
            return match outcome {
                ModalOutcome::Pending => (vec![], false),
                ModalOutcome::Cancelled => {
                    self.prompt = Prompt::None;
                    (vec![], false)
                }
                ModalOutcome::Confirmed => (self.submit_prompt(), false),
            };
        }
        // 重命名模态框。
        if self.is_typing() {
            match *ev {
                UiEvent::Key(Key::Escape) => {
                    self.sounds.push(UiSound::Back);
                    self.prompt = Prompt::None;
                }
                UiEvent::Key(Key::Enter) => return (self.submit_prompt(), false),
                UiEvent::Key(Key::Backspace) => {
                    if let Prompt::Rename { buf } = &mut self.prompt {
                        buf.pop();
                    }
                }
                UiEvent::Char(c) if !c.is_control() => {
                    if let Prompt::Rename { buf } = &mut self.prompt {
                        if buf.chars().count() < MAX_INPUT_CHARS {
                            buf.push(c);
                        }
                    }
                }
                UiEvent::Press {
                    button: Button::Left,
                    ..
                } => {
                    let (_, _, cancel, confirm) = self.rename_modal_rects();
                    let (x, y) = self.pointer;
                    if confirm.contains(x, y) {
                        return (self.submit_prompt(), false);
                    }
                    if cancel.contains(x, y) {
                        self.sounds.push(UiSound::Back);
                        self.prompt = Prompt::None;
                    }
                }
                _ => {}
            }
            return (vec![], false);
        }

        match *ev {
            UiEvent::Scroll(d) => {
                if !self.uses_columns()
                    || self.list_rect().contains(self.pointer.0, self.pointer.1)
                {
                    let max = self.worlds.len().saturating_sub(self.visible_rows());
                    self.scroll = self
                        .scroll
                        .saturating_add_signed(d.signum() as isize)
                        .min(max);
                }
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return (vec![], true);
            }
            UiEvent::Key(
                k @ (Key::Up | Key::Down | Key::Left | Key::Right | Key::Tab | Key::Enter),
            ) => {
                return self.handle_focus_key(k, reduced);
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => return self.click(reduced),
            _ => {}
        }
        (vec![], false)
    }

    pub(super) fn click(&mut self, reduced: bool) -> (Vec<TitleAction>, bool) {
        let (x, y) = self.pointer;
        let (back, ..) = self.footer_rects();
        if back.contains(x, y) {
            self.sounds.push(UiSound::Back);
            return (vec![], true);
        }
        if self.folder_rect().contains(x, y) {
            self.sounds.push(UiSound::Click);
            return (vec![TitleAction::OpenSaveFolder], false);
        }
        let vis = self.visible_rows();
        let end = (self.scroll + vis).min(self.worlds.len());
        let list_hit = !self.glass || self.list_rect().contains(x, y);
        for (slot, idx) in (self.scroll..end).enumerate() {
            if list_hit && self.row_rect(slot).contains(x, y) {
                self.selected = idx;
                self.focus = ManageFocus::List;
                self.reset_backup_to_latest();
                self.sounds.push(UiSound::Click);
                return (vec![], false);
            }
        }
        let (prev_b, next_b) = self.backup_nav_rects();
        if let Some(w) = self.current() {
            if prev_b.contains(x, y) {
                if !w.backups.is_empty() && self.backup_idx > 0 {
                    self.backup_idx -= 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                return (vec![], false);
            }
            if next_b.contains(x, y) {
                if self.backup_idx + 1 < w.backups.len() {
                    self.backup_idx += 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                return (vec![], false);
            }
        }
        if let Some(hit) = self.action_rects().iter().position(|r| r.contains(x, y)) {
            return self.trigger_action(hit, reduced);
        }
        (vec![], false)
    }
}
