//! 暂停菜单与单独静音子页之间的转发：事件分发、目录与最近声音同步。
#![forbid(unsafe_code)]

use super::{Menu, Page};
use crate::action::UiAction;
use crate::input::{Button, Key, UiEvent};
use crate::keybinds::gamepad::NavDir;
use crate::settings::audio::SoundChannel;
use crate::sound_mute_page::{MuteOutcome, SoundCatalogItem};

impl Menu {
    /// 当前是否打开了“单独静音…”子页。
    pub fn sound_mute_open(&self) -> bool {
        self.page == Page::SoundMute
    }

    /// 设置静音列表使用的完整内置声音清单。
    pub fn set_sound_catalog(&mut self, catalog: Vec<SoundCatalogItem>) {
        self.sound_mute_state.catalog = catalog;
    }

    /// 同步混音器最近听到的声音列表（最近排最前，包含已静音的）。
    pub fn set_recent_sounds(&mut self, recent: Vec<(String, SoundChannel)>) {
        self.sound_mute_state.recent = recent;
    }

    /// 设置或清除单独静音页底部的试听提示（如音量为 0）。
    pub fn set_sound_mute_notice(&mut self, notice: Option<String>) {
        self.sound_mute_state.notice = notice;
    }

    pub(super) fn sound_mute_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let out = match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                MuteOutcome::None
            }
            UiEvent::Key(Key::Escape) => {
                if self.sound_mute.cancel() {
                    self.sounds.push(crate::ui_audio::UiSound::Back);
                    MuteOutcome::None
                } else {
                    self.sounds.push(crate::ui_audio::UiSound::Back);
                    MuteOutcome::Back
                }
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.sound_mute.click(
                self.size,
                self.pointer,
                &mut self.sound_mute_state,
                &mut self.settings,
            ),
            UiEvent::Scroll(d) => {
                self.sound_mute
                    .scroll_by(self.size, d, &self.sound_mute_state, &self.settings);
                MuteOutcome::None
            }
            UiEvent::Char(c) => {
                self.sound_mute.type_char(c);
                MuteOutcome::None
            }
            UiEvent::Key(Key::Backspace) => {
                self.sound_mute.backspace();
                MuteOutcome::None
            }
            UiEvent::Key(Key::Up) => {
                self.sound_mute.nav(
                    self.size,
                    NavDir::Up,
                    &self.sound_mute_state,
                    &self.settings,
                );
                MuteOutcome::None
            }
            UiEvent::Key(Key::Down) => {
                self.sound_mute.nav(
                    self.size,
                    NavDir::Down,
                    &self.sound_mute_state,
                    &self.settings,
                );
                MuteOutcome::None
            }
            UiEvent::Key(Key::Enter) => self
                .sound_mute
                .confirm(&mut self.sound_mute_state, &mut self.settings),
            _ => MuteOutcome::None,
        };
        self.sounds.extend(self.sound_mute.take_sounds());
        match out {
            MuteOutcome::None => vec![],
            MuteOutcome::Changed => {
                vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))]
            }
            MuteOutcome::Preview { id, channel } => vec![UiAction::PreviewSound { id, channel }],
            MuteOutcome::Back => {
                self.page = Page::Settings;
                self.sound_mute.search_focus = false;
                vec![]
            }
        }
    }
}
