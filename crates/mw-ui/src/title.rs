//! 标题主菜单：新建世界、继续游戏、多人联机、世界管理、设置、退出与语义 Toast。
//!
//! 与暂停菜单一样只产出动作，不碰世界和存档；世界列表与是否有存档由调用方告知。

mod action;
mod connect;
mod connect_draw;
mod connect_input;
mod connect_lan;
mod connect_privacy;
pub use connect_lan::LanEntry;
#[cfg(test)]
mod connect_tests;
mod crash_banner;
mod crash_banner_draw;
#[cfg(test)]
mod crash_banner_tests;
mod create;
mod create_draw;
mod create_options;
mod create_options_draw;
mod create_options_draw_sub;
mod create_packs;
mod create_rules;
mod create_rules_draw;
mod credits;
mod draw;
mod gamerules;
mod hero;
mod landscapes;
mod manage;
mod manage_draw;
mod manage_focus;
mod manage_layout;
mod manage_modal;
mod manage_types;
mod nav;
mod pad;
#[cfg(test)]
mod polish_tests;
mod text;
mod trials;
mod trials_draw;
mod world_options;
pub use action::{
    ConnectMode, EditionChoice, PackSelection, TitleAction, TrialGroup, WorldProfileKind,
};
pub use gamerules::{
    GameruleGroup, GameruleKind, GameruleSelection, GameruleSpec, GameruleValue, GAMERULE_SPECS,
};
pub use landscapes::{LandscapeChoice, LandscapeSelection};
pub use manage_types::{WorldEntry, WorldHealthBadge};
pub use world_options::{
    CreateModeChoice, DifficultyChoice, FlatLayersSelection, WorldOptionsSelection,
    WorldPresetChoice, BIOME_SLUGS,
};
pub use {crash_banner::CrashBanner, credits::CreditsPage};

use crate::input::{Button, Key, UiEvent};
use crate::menu::{Menu, Page};
use crate::settings::Settings;
use crate::skin::Look;
use crate::ui_audio::UiSound;
use crate::widgets::ToastStack;
use connect::ConnectPage;
use crash_banner::CrashBannerView;
use create::CreatePage;
use manage::WorldManager;
use trials::TrialsPage;

const ITEMS: [&str; 7] = [
    "ui.title.new_world",
    "ui.title.continue",
    "ui.title.multiplayer",
    "ui.title.manage",
    "ui.title.settings",
    "ui.title.fitting",
    "ui.title.exit",
];
/// 角落里的致谢按钮排在主菜单各项之后，键盘和手柄焦点按这个序号走到它。
const CREDITS: usize = ITEMS.len();
/// 左下角的功能试玩按钮，宿主给了场景才有。
const TRIALS: usize = CREDITS + 1;

pub struct Title {
    text_sel: crate::text_select::TextSelect,
    menu: Menu,
    manage: WorldManager,
    create: CreatePage,
    connect: ConnectPage,
    credits: CreditsPage,
    trials: TrialsPage,
    crash: CrashBannerView,
    toasts: ToastStack,
    build_info: String,
    in_create: bool,
    in_connect: bool,
    in_credits: bool,
    in_trials: bool,
    in_settings: bool,
    in_manage: bool,
    has_save: bool,
    size: (f32, f32),
    pointer: (f32, f32),
    focus: Option<usize>,
    sounds: Vec<UiSound>,
}

impl Title {
    pub fn new(size: (f32, f32), settings: Settings, has_save: bool) -> Self {
        let glass = settings.look() == Look::Glass;
        let mut menu = Menu::new(size, settings);
        menu.page = Page::Settings;
        Self {
            text_sel: Default::default(),
            menu,
            manage: WorldManager::new(size, glass),
            create: CreatePage::new(size),
            connect: ConnectPage::new(size),
            credits: CreditsPage::new(size),
            trials: TrialsPage::new(size),
            crash: CrashBannerView::new(size),
            toasts: ToastStack::new(),
            build_info: String::new(),
            in_create: false,
            in_connect: false,
            in_credits: false,
            in_trials: false,
            in_settings: false,
            in_manage: false,
            has_save,
            size,
            pointer: (0.0, 0.0),
            focus: None,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空待播放的标题界面语义音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn in_any_subpage(&self) -> bool {
        self.in_create
            || self.in_connect
            || self.in_credits
            || self.in_trials
            || self.in_settings
            || self.in_manage
    }

    /// 当前是否处于文本框编辑状态（新建种子、联机连接、重命名或搜索输入）。
    pub fn is_text_editing(&self) -> bool {
        self.in_create
            || self.in_connect
            || (self.in_manage && self.manage.is_typing())
            || (self.in_settings && self.menu.typing())
    }

    pub fn settings(&self) -> &Settings {
        &self.menu.settings
    }

    pub fn event(&mut self, ev: &UiEvent) -> Vec<TitleAction> {
        let Some(erase) = self.text_sel.filter(ev) else {
            return vec![];
        };
        let mut actions = Vec::new();
        for _ in 0..erase {
            actions.extend(self.dispatch(&UiEvent::Key(Key::Backspace)));
        }
        actions.extend(self.dispatch(ev));
        actions
    }

    fn dispatch(&mut self, ev: &UiEvent) -> Vec<TitleAction> {
        let reduced = self.settings().accessibility.reduces_motion();
        if let UiEvent::Tick { dt } = *ev {
            self.toasts.tick(dt, reduced);
            self.manage.tick(dt, reduced);
            return vec![];
        }
        if self.in_settings {
            let mut out = Vec::new();
            let actions = self.menu.event(ev);
            let menu_sounds = self.menu.take_sounds();
            if actions.contains(&crate::UiAction::OpenPerfTest) {
                if menu_sounds.is_empty() {
                    self.sounds.push(UiSound::Click);
                } else {
                    self.sounds.extend(menu_sounds);
                }
                return vec![TitleAction::PerfTest];
            }
            self.sounds.extend(menu_sounds);
            for a in &actions {
                if let crate::UiAction::PreviewSound { id, channel } = a {
                    out.push(TitleAction::PreviewSound {
                        id: id.clone(),
                        channel: *channel,
                    });
                }
            }
            if actions
                .iter()
                .any(|a| matches!(a, crate::UiAction::SettingsChanged(_)))
            {
                out.push(TitleAction::SettingsChanged(Box::new(
                    self.menu.settings.clone(),
                )));
            }
            if self.menu.page == Page::Main {
                self.menu.page = Page::Settings;
                self.in_settings = false;
                self.manage
                    .set_glass(self.menu.settings.look() == Look::Glass);
                out.push(TitleAction::SettingsDone(Box::new(
                    self.menu.settings.clone(),
                )));
            }
            return out;
        }
        if self.in_create {
            let (actions, close) = self.create.event(ev);
            self.sounds.extend(self.create.take_sounds());
            if close {
                self.in_create = false;
            }
            return actions;
        }
        if self.in_connect {
            let (mut actions, close) = self.connect.event(ev);
            self.sounds.extend(self.connect.take_sounds());
            if std::mem::take(&mut self.connect.privacy_toggled) {
                self.menu.settings.privacy_mode = !self.menu.settings.privacy_mode;
                self.sounds
                    .push(UiSound::Toggle(self.menu.settings.privacy_mode));
                actions.push(TitleAction::SettingsDone(Box::new(
                    self.menu.settings.clone(),
                )));
            }
            if close {
                self.in_connect = false;
            }
            return actions;
        }
        if self.in_credits {
            self.in_credits = !self.credits.event(ev);
            self.sounds.extend(self.credits.take_sounds());
            return vec![];
        }
        if self.in_trials {
            let (actions, close) = self.trials.event(ev);
            self.sounds.extend(self.trials.take_sounds());
            self.in_trials = !close;
            return actions;
        }
        if self.in_manage {
            let (actions, close) = self.manage.event(ev, reduced);
            self.sounds.extend(self.manage.take_sounds());
            if close {
                self.in_manage = false;
            }
            return actions;
        }
        let (crash_actions, consumed) = self.crash.event(ev);
        self.sounds.extend(self.crash.take_sounds());
        if consumed {
            return crash_actions;
        }
        match *ev {
            UiEvent::Move { x, y } => {
                self.pointer = (x, y);
                self.focus = None;
                vec![]
            }
            UiEvent::Key(Key::Up | Key::Down) => {
                self.step_focus(*ev == UiEvent::Key(Key::Up));
                vec![]
            }
            UiEvent::Press {
                button: Button::Left,
                ..
            } => self.activate(self.hit()),
            UiEvent::Key(Key::Enter) if self.focus.is_some() => self.activate(self.focus),
            UiEvent::Key(Key::Enter) if !self.manage.list_ready() => vec![],
            UiEvent::Key(Key::Enter) if self.has_save => {
                self.sounds.push(UiSound::Click);
                vec![TitleAction::Continue]
            }
            UiEvent::Key(Key::Enter) => {
                self.sounds.push(UiSound::Click);
                self.open_create();
                vec![]
            }
            _ => vec![],
        }
    }
}
