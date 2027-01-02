//! 暂停菜单和设置页。

mod draw;
mod keys;
mod lab;
mod lan;
mod lan_draw;
mod nav;
mod shader_packs;
mod sound_mute;

use crate::action::UiAction;
use crate::input::{is_left_press, Button, Key, UiEvent};
use crate::keys_page::KeysPage;
use crate::pad_binds_page::PadBindsPage;
use crate::settings::Settings;
use crate::settings_page::{Outcome, SettingsPage};
use crate::shader_packs::ShaderPackPage;
use crate::sound_mute_page::{SoundMutePage, SoundMuteState};
use crate::ui_audio::UiSound;
mod event;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Main,
    Settings,
    Keys,
    PadBinds,
    SoundMute,
    ShaderPacks,
    Lab,
    Lan,
    Advancements,
    Stats,
}

pub use lab::LabRow;
pub use lan::LanStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MainRow {
    Single(&'static str),
    Pair(&'static str, &'static str),
}

const MAIN_ITEMS: [MainRow; 4] = [
    MainRow::Single("ui.menu.resume"),
    MainRow::Pair("ui.menu.advancements", "ui.menu.stats"),
    MainRow::Single("ui.menu.settings"),
    MainRow::Pair("ui.menu.quit_to_title", "ui.menu.exit"),
];
const WIDTH: f32 = 320.0;
const ROW: f32 = 30.0;
const GAP: f32 = 8.0;

pub struct Menu {
    pub page: Page,
    pub settings: Settings,
    size: (f32, f32),
    pointer: (f32, f32),
    main_focus: Option<usize>,
    settings_page: SettingsPage,
    keys: KeysPage,
    pad_binds: PadBindsPage,
    sound_mute: SoundMutePage,
    sound_mute_state: SoundMuteState,
    shader_packs: ShaderPackPage,
    /// 实验项；为空时主菜单没有实验功能入口。
    pub lab: Vec<LabRow>,
    /// 局域网开放页；`None` 时主菜单没有这个入口。
    lan: Option<lan::LanPage>,
    /// 进度里程碑树子页。
    pub advancements: crate::advancements_screen::AdvancementsScreen,
    /// 全量玩家行为统计子页。
    pub stats: crate::stats_screen::StatsScreen,
    /// 底部功能键提示的输入设备模式（键鼠 / 手柄）。
    pub prompt_mode: crate::keybinds::pad_adapter::InputPromptMode,
    touch: bool,
    scale: f32,
    sounds: Vec<UiSound>,
}

impl Menu {
    pub fn new(size: (f32, f32), settings: Settings) -> Self {
        Self::with_recipes(size, settings, false)
    }

    /// 创建暂停菜单并控制按键设置页是否展示全局配方查询键。
    pub fn with_recipes(size: (f32, f32), settings: Settings, show_recipes: bool) -> Self {
        Self {
            page: Page::Main,
            settings,
            size,
            pointer: (0.0, 0.0),
            main_focus: None,
            settings_page: SettingsPage::default(),
            keys: KeysPage {
                show_recipes,
                ..KeysPage::default()
            },
            pad_binds: PadBindsPage::default(),
            sound_mute: SoundMutePage::default(),
            sound_mute_state: SoundMuteState::default(),
            shader_packs: ShaderPackPage::default(),
            lab: Vec::new(),
            lan: None,
            advancements: crate::advancements_screen::AdvancementsScreen::default(),
            stats: crate::stats_screen::StatsScreen::default(),
            prompt_mode: crate::keybinds::pad_adapter::InputPromptMode::KeyboardMouse,
            touch: false,
            scale: 1.0,
            sounds: Vec::new(),
        }
    }

    /// 取出并清空待播放的暂停菜单及子页音效事件队列。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 窗口尺寸或界面缩放变化后重新布局，保留当前页和设置。
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// 更新设置页声音分页列出的输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.settings_page.set_audio_devices(devices);
    }

    /// 填入当前光影包和设备缺的画质项，高级画质页据此禁用并说明原因。
    pub fn set_pack_support(&mut self, pack: &crate::settings::picture::sample::PackInfo) {
        self.settings_page.set_pack_support(pack);
    }

    /// 设置声音分页底部的输出设备切换或错误提示。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.settings_page.set_audio_notice(notice);
    }

    /// 主菜单各行的文字键（保持紧凑行数以适配横屏手机触屏最小高度）。
    pub(super) fn main_items(&self) -> Vec<MainRow> {
        let mut items = MAIN_ITEMS.to_vec();
        items.insert(3, MainRow::Single("ui.menu.save"));
        if !self.lab.is_empty() {
            items.insert(3, MainRow::Single("ui.menu.lab"));
        }
        if self.lan.is_some() {
            items.insert(3, MainRow::Single("ui.menu.lan"));
        }
        items
    }

    /// 展开后的主菜单可点击按钮键列表（供键盘上下聚焦与 `Enter` 确认）。
    pub(super) fn flat_main_keys(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        for row in self.main_items() {
            match row {
                MainRow::Single(k) => out.push(k),
                MainRow::Pair(a, b) => {
                    out.push(a);
                    out.push(b);
                }
            }
        }
        out
    }

    /// 同步进度里程碑账本与玩家统计快照（开着暂停菜单时即时刷新）。
    pub fn sync_advancements_stats(
        &mut self,
        progress: mw_quest::AdvProgress,
        stats: mw_quest::PlayerStats,
        lang: &str,
    ) {
        self.advancements.sync(progress, lang);
        self.stats.sync(stats);
    }

    /// 停在设置页的“界面”页签上。
    pub(crate) fn show_interface_settings(&mut self) {
        self.open_page(Page::Settings);
        self.settings_page.show_interface();
    }

    fn open_page(&mut self, page: Page) {
        self.page = page;
        self.main_focus = None;
    }

    fn settings_event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        let out = self
            .settings_page
            .event(self.size, self.pointer, ev, &mut self.settings);
        self.sounds.extend(self.settings_page.take_sounds());
        match out {
            Outcome::None => vec![],
            Outcome::Changed => vec![UiAction::SettingsChanged(Box::new(self.settings.clone()))],
            Outcome::Done => {
                self.page = Page::Main;
                vec![]
            }
            Outcome::OpenKeys => {
                self.page = Page::Keys;
                vec![]
            }
            Outcome::OpenPerf => vec![UiAction::OpenPerfTest],
            Outcome::Restart => vec![UiAction::Restart],
            Outcome::OpenShaderPacks => {
                self.shader_packs.open();
                self.page = Page::ShaderPacks;
                vec![]
            }
            Outcome::OpenPadBinds => {
                self.page = Page::PadBinds;
                vec![]
            }
            Outcome::OpenSoundMute => {
                self.page = Page::SoundMute;
                vec![]
            }
        }
    }
}

#[cfg(test)]
mod tests;
