//! 标题菜单世界管理面板：卡片化列表、全焦点闭环与标准模态确认框。
//!
//! 本模块不触碰文件系统或墙钟，只维护面板交互状态并产出 [`TitleAction`]。

use super::manage_focus::ManageFocus;
use super::manage_types::WorldEntry;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::title::TitleAction;
use crate::ui_audio::UiSound;
use crate::widgets::{ModalOutcome, ModalSpec, ModalState, ModalTone};

pub(super) const ROW_GAP: f32 = 5.0;
const MAX_INPUT_CHARS: usize = 64;

pub(super) enum Prompt {
    None,
    Rename { buf: String },
    DeleteConfirm,
}

pub(super) struct WorldManager {
    pub worlds: Vec<WorldEntry>,
    pub selected: usize,
    pub(super) backup_idx: usize,
    pub(super) scroll: usize,
    pub(super) prompt: Prompt,
    pub(super) delete_modal: ModalState,
    pub(super) focus: ManageFocus,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub status: Option<String>,
    pub(super) sounds: Vec<UiSound>,
}

impl WorldManager {
    pub(super) fn new(size: (f32, f32)) -> Self {
        Self {
            worlds: Vec::new(),
            selected: 0,
            backup_idx: 0,
            scroll: 0,
            prompt: Prompt::None,
            delete_modal: ModalState::default(),
            focus: ManageFocus::List,
            size,
            pointer: (0.0, 0.0),
            status: None,
            sounds: Vec::new(),
        }
    }

    pub(super) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
        self.ensure_visible();
    }

    pub(super) fn tick(&mut self, dt: f32, reduced: bool) {
        if self.delete_modal.open {
            self.delete_modal.tick(dt, reduced);
        }
    }

    pub(super) fn set_worlds(&mut self, worlds: Vec<WorldEntry>) {
        let prev = self.current().map(|w| w.slug.clone());
        self.worlds = worlds;
        self.selected = prev
            .as_deref()
            .and_then(|slug| self.worlds.iter().position(|w| w.slug == slug))
            .unwrap_or(0)
            .min(self.worlds.len().saturating_sub(1));
        self.reset_backup_to_latest();
        self.ensure_visible();
        if self.worlds.is_empty() {
            self.prompt = Prompt::None;
            self.delete_modal.open = false;
        }
    }

    pub(super) fn select_slug(&mut self, slug: &str) {
        if let Some(i) = self.worlds.iter().position(|w| w.slug == slug) {
            self.selected = i;
            self.reset_backup_to_latest();
            self.ensure_visible();
        }
    }

    pub(super) fn is_editing(&self) -> bool {
        !matches!(self.prompt, Prompt::None)
    }

    pub(super) fn is_typing(&self) -> bool {
        matches!(self.prompt, Prompt::Rename { .. })
    }

    pub(super) fn current(&self) -> Option<&WorldEntry> {
        self.worlds.get(self.selected)
    }

    pub(super) fn current_backup(&self) -> Option<&str> {
        let w = self.current()?;
        w.backups.get(self.backup_idx).map(String::as_str)
    }

    pub(super) fn reset_backup_to_latest(&mut self) {
        let len = self.current().map_or(0, |w| w.backups.len());
        self.backup_idx = len.saturating_sub(1);
    }

    pub(super) fn delete_spec_strings(&self) -> (String, String, String, String) {
        let name = self.current().map_or("", |w| w.display_name.as_str());
        (
            crate::i18n::tr("ui.manage.delete_title"),
            crate::i18n::tr_args("ui.manage.confirm_delete_prompt", &[("name", name)]),
            crate::i18n::tr("ui.manage.cancel"),
            crate::i18n::tr("ui.manage.confirm_delete"),
        )
    }

    fn submit_prompt(&mut self) -> Vec<TitleAction> {
        let Some(world) = self.current() else {
            self.prompt = Prompt::None;
            return vec![];
        };
        let slug = world.slug.clone();
        match &self.prompt {
            Prompt::Rename { buf } => {
                let new_name = buf.trim().to_owned();
                if new_name.is_empty() {
                    self.sounds.push(UiSound::Denied);
                    return vec![];
                }
                self.prompt = Prompt::None;
                self.sounds.push(UiSound::Click);
                vec![TitleAction::RenameWorld { slug, new_name }]
            }
            Prompt::DeleteConfirm => {
                let confirm_slug = slug.clone();
                self.prompt = Prompt::None;
                self.delete_modal.open = false;
                vec![TitleAction::DeleteWorld { slug, confirm_slug }]
            }
            Prompt::None => vec![],
        }
    }

    /// 处理事件，返回 `(动作列表, 是否退出世界管理页)`。
    pub(super) fn event(&mut self, ev: &UiEvent, reduced: bool) -> (Vec<TitleAction>, bool) {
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
                let max = self.worlds.len().saturating_sub(self.visible_rows()) as i32;
                self.scroll = (self.scroll as i32 + d.signum()).clamp(0, max) as usize;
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

    fn click(&mut self, reduced: bool) -> (Vec<TitleAction>, bool) {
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
        for (slot, idx) in (self.scroll..end).enumerate() {
            if self.row_rect(slot).contains(x, y) {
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
