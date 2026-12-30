//! 世界管理面板的完整键盘/手柄焦点链（列表 ↔ 备份翻页 ↔ 7 项操作钮 ↔ 文件夹/返回）。

use super::manage::{Prompt, WorldManager};
use crate::input::Key;
use crate::title::TitleAction;
use crate::ui_audio::UiSound;

/// 世界管理页焦点停靠点。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ManageFocus {
    /// 世界卡片列表。
    #[default]
    List,
    /// 上一份备份按钮。
    BackupPrev,
    /// 下一份备份按钮。
    BackupNext,
    /// 7 项世界操作按钮（0..7）。
    Action(usize),
    /// 打开存档文件夹按钮。
    Folder,
    /// 返回标题按钮。
    Back,
}

impl ManageFocus {
    const ORDER: [Self; 12] = [
        Self::List,
        Self::BackupPrev,
        Self::BackupNext,
        Self::Action(0),
        Self::Action(1),
        Self::Action(2),
        Self::Action(3),
        Self::Action(4),
        Self::Action(5),
        Self::Action(6),
        Self::Folder,
        Self::Back,
    ];

    pub(super) fn step(self, delta: isize) -> Self {
        let idx = Self::ORDER.iter().position(|&f| f == self).unwrap_or(0) as isize;
        let next = (idx + delta).rem_euclid(Self::ORDER.len() as isize) as usize;
        Self::ORDER[next]
    }
}

impl WorldManager {
    /// 处理非弹窗状态下的方向键、Tab 与 Enter 焦点导航。
    pub(super) fn handle_focus_key(&mut self, key: Key, reduced: bool) -> (Vec<TitleAction>, bool) {
        match key {
            Key::Tab => {
                self.focus = self.focus.step(1);
                (vec![], false)
            }
            Key::Left => {
                self.focus = match self.focus {
                    ManageFocus::List => ManageFocus::Back,
                    other => other.step(-1),
                };
                (vec![], false)
            }
            Key::Right => {
                self.focus = match self.focus {
                    ManageFocus::List => ManageFocus::Action(0),
                    other => other.step(1),
                };
                (vec![], false)
            }
            Key::Up => {
                match self.focus {
                    ManageFocus::List => {
                        if self.selected > 0 {
                            self.selected -= 1;
                            self.reset_backup_to_latest();
                            self.ensure_visible();
                        } else {
                            self.focus = ManageFocus::Back;
                        }
                    }
                    ManageFocus::BackupPrev | ManageFocus::BackupNext => {
                        self.focus = ManageFocus::List;
                    }
                    ManageFocus::Action(i) => {
                        let cols = self.action_columns();
                        if i >= cols {
                            self.focus = ManageFocus::Action(i - cols);
                        } else {
                            self.focus = ManageFocus::BackupPrev;
                        }
                    }
                    ManageFocus::Folder | ManageFocus::Back => {
                        let cols = self.action_columns();
                        self.focus = ManageFocus::Action(6 / cols * cols);
                    }
                }
                (vec![], false)
            }
            Key::Down => {
                match self.focus {
                    ManageFocus::List => {
                        if self.selected + 1 < self.worlds.len() {
                            self.selected += 1;
                            self.reset_backup_to_latest();
                            self.ensure_visible();
                        } else {
                            self.focus = ManageFocus::BackupPrev;
                        }
                    }
                    ManageFocus::BackupPrev | ManageFocus::BackupNext => {
                        self.focus = ManageFocus::Action(0);
                    }
                    ManageFocus::Action(i) => {
                        let next = i + self.action_columns();
                        if next < 7 {
                            self.focus = ManageFocus::Action(next);
                        } else {
                            self.focus = ManageFocus::Folder;
                        }
                    }
                    ManageFocus::Folder | ManageFocus::Back => {
                        self.focus = ManageFocus::List;
                    }
                }
                (vec![], false)
            }
            Key::Enter => self.confirm_focus(reduced),
            _ => (vec![], false),
        }
    }

    fn confirm_focus(&mut self, reduced: bool) -> (Vec<TitleAction>, bool) {
        match self.focus {
            ManageFocus::List => self.trigger_action(0, reduced),
            ManageFocus::BackupPrev => {
                if self.current().is_some_and(|w| !w.backups.is_empty()) && self.backup_idx > 0 {
                    self.backup_idx -= 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                (vec![], false)
            }
            ManageFocus::BackupNext => {
                if self
                    .current()
                    .is_some_and(|w| self.backup_idx + 1 < w.backups.len())
                {
                    self.backup_idx += 1;
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.push(UiSound::Denied);
                }
                (vec![], false)
            }
            ManageFocus::Action(i) => self.trigger_action(i, reduced),
            ManageFocus::Folder => {
                self.sounds.push(UiSound::Click);
                (vec![TitleAction::OpenSaveFolder], false)
            }
            ManageFocus::Back => {
                self.sounds.push(UiSound::Back);
                (vec![], true)
            }
        }
    }

    pub(super) fn trigger_action(&mut self, idx: usize, reduced: bool) -> (Vec<TitleAction>, bool) {
        let Some(world) = self.current().cloned() else {
            self.sounds.push(UiSound::Denied);
            return (vec![], false);
        };
        match idx {
            0 => {
                self.sounds.push(UiSound::Click);
                (vec![TitleAction::OpenWorld { slug: world.slug }], false)
            }
            1 => {
                self.sounds.push(UiSound::Click);
                self.prompt = Prompt::Rename {
                    buf: world.display_name,
                };
                (vec![], false)
            }
            2 => {
                self.sounds.push(UiSound::Click);
                (vec![TitleAction::CopyWorld { slug: world.slug }], false)
            }
            3 => {
                self.sounds.push(UiSound::Click);
                (vec![TitleAction::BackupWorld { slug: world.slug }], false)
            }
            4 => {
                if let Some(backup) = self.current_backup().map(str::to_owned) {
                    self.sounds.push(UiSound::Click);
                    return (
                        vec![TitleAction::RestoreBackup {
                            slug: world.slug,
                            backup,
                        }],
                        false,
                    );
                }
                self.sounds.push(UiSound::Denied);
                (vec![], false)
            }
            5 => {
                self.sounds.push(UiSound::Click);
                (vec![TitleAction::ExportWorld { slug: world.slug }], false)
            }
            6 => {
                self.sounds.push(UiSound::Click);
                self.prompt = Prompt::DeleteConfirm;
                self.delete_modal
                    .open(crate::widgets::ModalTone::Danger, reduced);
                (vec![], false)
            }
            _ => (vec![], false),
        }
    }
}
