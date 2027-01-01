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
mod event;

pub(super) const ROW_GAP: f32 = 5.0;
const MAX_INPUT_CHARS: usize = 64;

pub(super) enum Prompt {
    None,
    Rename { buf: String },
    DeleteConfirm,
}

#[derive(Clone, Copy, Default)]
pub(super) enum WorldList {
    #[default]
    Ready,
    Reading(f32),
    Failed,
}

pub(super) struct WorldManager {
    pub(super) list: WorldList,
    pub worlds: Vec<WorldEntry>,
    pub selected: usize,
    pub(super) backup_idx: usize,
    pub(super) scroll: usize,
    pub(super) glass: bool,
    pub(super) prompt: Prompt,
    pub(super) delete_modal: ModalState,
    pub(super) focus: ManageFocus,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub status: Option<String>,
    pub(super) sounds: Vec<UiSound>,
}

impl WorldManager {
    pub(super) fn new(size: (f32, f32), glass: bool) -> Self {
        Self {
            list: WorldList::Ready,
            worlds: Vec::new(),
            selected: 0,
            backup_idx: 0,
            scroll: 0,
            glass,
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

    pub(super) fn set_glass(&mut self, glass: bool) {
        if self.glass != glass {
            self.glass = glass;
            self.ensure_visible();
        }
    }

    pub(super) fn tick(&mut self, dt: f32, reduced: bool) {
        if let WorldList::Reading(time) = &mut self.list {
            *time = if reduced { 0. } else { (*time + dt) % 1.2 };
        }
        if self.delete_modal.open {
            self.delete_modal.tick(dt, reduced);
        }
    }

    pub(super) fn list_ready(&self) -> bool {
        matches!(self.list, WorldList::Ready)
    }

    pub(super) fn list_message(&self) -> Option<String> {
        match self.list {
            WorldList::Ready => None,
            WorldList::Reading(time) => {
                let label = crate::i18n::tr("ui.title.reading_worlds");
                Some(format!("{label}{}", ".".repeat(1 + (time / 0.4) as usize)))
            }
            WorldList::Failed => Some(crate::i18n::tr("ui.title.worlds_failed")),
        }
    }

    pub(super) fn set_worlds(&mut self, worlds: Vec<WorldEntry>) {
        self.list = WorldList::Ready;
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
}
