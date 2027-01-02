//! 从 `menu` 拆出：`event`、`main_action`。

use super::*;

impl Menu {
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        if self.page == Page::Keys {
            return self.keys_event(ev);
        } else if self.page == Page::SoundMute {
            return self.sound_mute_event(ev);
        } else if self.page == Page::ShaderPacks {
            return self.shader_pack_event(ev);
        } else if self.page == Page::PadBinds {
            if let Some(actions) = self.pad_binds_nav_event(ev) {
                return actions;
            }
        } else if self.page == Page::Lab {
            return self.lab_event(ev);
        } else if self.page == Page::Lan {
            return self.lan_event(ev);
        } else if self.page == Page::Advancements {
            if let UiEvent::Move { x, y } = *ev {
                self.pointer = (x, y);
            }
            let back = self.advancements.event(self.size, self.pointer, ev);
            self.sounds.extend(self.advancements.take_sounds());
            if back {
                self.page = Page::Main;
            }
            return vec![];
        } else if self.page == Page::Stats {
            if let UiEvent::Move { x, y } = *ev {
                self.pointer = (x, y);
            }
            let back = self.stats.event(self.size, self.pointer, ev);
            self.sounds.extend(self.stats.take_sounds());
            if back {
                self.page = Page::Main;
            }
            return vec![];
        }
        match (ev, self.page) {
            (&UiEvent::Move { x, y }, _) => {
                self.pointer = (x, y);
                self.main_focus = None;
                if self.page == Page::Settings {
                    return self.settings_event(ev);
                }
                vec![]
            }
            (UiEvent::Key(Key::Escape), Page::Main) => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            (UiEvent::Key(Key::Escape), Page::Settings) => {
                self.sounds.push(UiSound::Back);
                // 画质和镜头子页先退回画面页。
                if !self.settings_page.back() {
                    self.page = Page::Main;
                }
                vec![]
            }
            (UiEvent::Key(Key::Escape), Page::PadBinds) => {
                self.sounds.push(UiSound::Back);
                if self.pad_binds.listening.take().is_none() {
                    self.page = Page::Settings;
                }
                vec![]
            }
            (ev, Page::PadBinds) if is_left_press(ev) => {
                match self
                    .pad_binds
                    .click(self.size, self.pointer, &mut self.settings)
                {
                    Some(true) => self.page = Page::Settings,
                    Some(false) => {}
                    None => self.pad_binds.cancel(),
                }
                self.sounds.extend(self.pad_binds.take_sounds());
                vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))]
            }
            (
                UiEvent::Release { .. }
                | UiEvent::Scroll(_)
                | UiEvent::Key(
                    Key::Up
                    | Key::Down
                    | Key::Left
                    | Key::Right
                    | Key::Enter
                    | Key::Tab
                    | Key::PrevPage
                    | Key::NextPage,
                ),
                Page::Settings,
            ) => self.settings_event(ev),
            (UiEvent::Press { .. }, Page::Settings) => self.settings_event(ev),
            (UiEvent::Key(Key::Up | Key::Down), Page::Main) => {
                let len = self.flat_main_keys().len();
                let next = match (self.main_focus, ev) {
                    (None, _) => 0,
                    (Some(i), UiEvent::Key(Key::Up)) => (i + len - 1) % len,
                    (Some(i), _) => (i + 1) % len,
                };
                self.main_focus = Some(next);
                vec![]
            }
            (UiEvent::Key(Key::Enter), Page::Main) => {
                let key = self
                    .main_focus
                    .and_then(|i| self.flat_main_keys().get(i).copied());
                self.main_action(key)
            }
            (
                UiEvent::Press {
                    button: Button::Left,
                    ..
                },
                Page::Main,
            ) => self.main_action(self.hit_main_key()),
            _ => vec![],
        }
    }

    pub(super) fn main_action(&mut self, key: Option<&'static str>) -> Vec<UiAction> {
        match key {
            Some("ui.menu.resume") => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::Closed]
            }
            Some("ui.menu.advancements") => {
                self.sounds.push(UiSound::Click);
                self.open_page(Page::Advancements);
                vec![]
            }
            Some("ui.menu.stats") => {
                self.sounds.push(UiSound::Click);
                self.open_page(Page::Stats);
                vec![]
            }
            Some("ui.menu.settings") => {
                self.sounds.push(UiSound::Click);
                self.page = Page::Settings;
                vec![]
            }
            Some("ui.menu.lab") => {
                self.sounds.push(UiSound::Click);
                self.open_page(Page::Lab);
                vec![]
            }
            Some("ui.menu.lan") => {
                self.sounds.push(UiSound::Click);
                self.open_page(Page::Lan);
                vec![]
            }
            Some("ui.menu.save") => {
                self.sounds.push(UiSound::Click);
                vec![UiAction::SaveGame]
            }
            Some("ui.menu.quit_to_title") => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::QuitToTitle]
            }
            Some("ui.menu.exit") => {
                self.sounds.push(UiSound::Back);
                vec![UiAction::ExitGame]
            }
            _ => vec![],
        }
    }
}
