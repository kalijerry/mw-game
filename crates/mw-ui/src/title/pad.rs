//! 标题菜单的改键监听 forwarding 与手柄/键盘焦点步进逻辑。
#![forbid(unsafe_code)]

use super::{CrashBanner, Title, TitleAction, WorldEntry, TRIALS};
use crate::keybinds::gamepad::PadButton;
use crate::notice::NoticeLevel;

impl Title {
    /// 推入一条标题层语义 Toast 通知（彻底取代裸 `egui::Area` 红字提示）。
    pub fn push_toast(&mut self, text: impl Into<String>, level: NoticeLevel) {
        self.toasts.push(text, level);
    }

    /// 设置右下角展示的精简版本与图形后端标识文本。
    pub fn set_build_info(&mut self, info: impl Into<String>) {
        self.build_info = info.into();
    }

    /// 返回最近游玩的世界摘要（世界列表首项），供主 CTA 副行展示。
    pub fn recent_world(&self) -> Option<&WorldEntry> {
        self.manage.worlds.first()
    }

    /// 附带世界列表摘要构建标题菜单。
    pub fn with_worlds(mut self, worlds: Vec<WorldEntry>) -> Self {
        self.set_worlds(worlds);
        self
    }

    /// 扫描期间不允许继续游戏或操作旧条目。保留当前选择供刷新后恢复。
    pub fn begin_world_scan(&mut self) -> Option<String> {
        let selected = self.manage.current().map(|w| w.slug.clone());
        self.set_worlds(Vec::new());
        self.manage.list = super::manage::WorldList::Reading(0.);
        selected
    }

    /// 扫描异常结束时不把错误显示成空存档。
    pub fn world_scan_failed(&mut self) {
        self.manage.list = super::manage::WorldList::Failed;
    }

    /// 更新世界管理列表并同步 `has_save`。
    pub fn set_worlds(&mut self, worlds: Vec<WorldEntry>) {
        self.has_save = !worlds.is_empty();
        self.manage.set_worlds(worlds);
    }

    /// 设置世界管理页底部的状态或结果提示。
    pub fn set_status(&mut self, status: Option<String>) {
        self.manage.status = status;
    }

    /// 设置或清除标题页顶部的新崩溃报告提示横幅。
    pub fn set_crash_banner(&mut self, banner: Option<CrashBanner>) {
        self.crash.set_banner(banner);
    }

    /// 当前是否正在展示崩溃提示横幅。
    pub fn has_crash_banner(&self) -> bool {
        self.crash.banner().is_some()
    }

    /// 更新标题设置页声音分页列出的输出设备名称列表。
    pub fn set_audio_devices(&mut self, devices: Vec<String>) {
        self.menu.set_audio_devices(devices);
    }

    /// 设置标题设置页声音分页的设备切换或错误提示。
    pub fn set_audio_notice(&mut self, notice: Option<String>) {
        self.menu.set_audio_notice(notice);
    }

    /// 设置标题设置静音子页使用的完整内置声音清单。
    pub fn set_sound_catalog(&mut self, catalog: Vec<crate::sound_mute_page::SoundCatalogItem>) {
        self.menu.set_sound_catalog(catalog);
    }

    /// 接收宿主回传的光影列表、参数与待确认的操作。
    pub fn update_shader_packs(&mut self, update: crate::shader_packs::EditorUpdate) {
        self.menu.update_shader_packs(update);
    }

    /// 换上宿主给的光影包内容。
    pub fn set_shader_packs(&mut self, view: crate::shader_packs::ShaderPackView) {
        self.menu.set_shader_packs(view);
    }

    /// 同步最近听到的声音列表给标题设置静音子页。
    pub fn set_recent_sounds(
        &mut self,
        recent: Vec<(String, crate::settings::audio::SoundChannel)>,
    ) {
        self.menu.set_recent_sounds(recent);
    }

    /// 设置或清除标题设置静音子页底部的试听提示。
    pub fn set_sound_mute_notice(&mut self, notice: Option<String>) {
        self.menu.set_sound_mute_notice(notice);
    }

    /// 标题设置是否停在“单独静音…”子页。
    pub fn sound_mute_open(&self) -> bool {
        self.in_settings && self.menu.sound_mute_open()
    }

    /// 按世界标识选中世界管理列表中的条目。
    pub fn set_selected_world(&mut self, slug: &str) {
        self.manage.select_slug(slug);
    }

    /// 标题设置里的键盘按键页是否正在等待新键。
    pub fn listening_key(&self) -> bool {
        self.in_settings && self.menu.listening()
    }

    /// 把物理键名绑给标题设置键盘按键页里正在等待的动作。
    pub fn bind_key(&mut self, key: &str) -> Vec<TitleAction> {
        if !self.in_settings {
            return vec![];
        }
        self.menu
            .bind_key(key)
            .into_iter()
            .filter_map(|a| match a {
                crate::UiAction::SettingsChanged(s) => Some(TitleAction::SettingsChanged(s)),
                _ => None,
            })
            .collect()
    }

    /// 取走标题设置按键页上刚点的导出或导入请求。
    pub fn take_keymap_request(&mut self) -> Option<crate::KeymapRequest> {
        self.menu.take_keymap_request()
    }

    /// 当前按键方案的文本。
    pub fn export_keys(&self) -> String {
        self.menu.export_keys()
    }

    /// 换上读进来的方案；文本不对时返回 `false`。
    pub fn import_keys(&mut self, text: &str) -> bool {
        self.menu.import_keys(text)
    }

    /// 在按键页底部显示一句话。
    pub fn set_keymap_note(&mut self, note: String) {
        self.menu.set_keymap_note(note);
    }

    /// 标题设置里的手柄改键页是否正在等待手柄按键。
    pub fn listening_pad(&self) -> bool {
        self.in_settings && self.menu.listening_pad()
    }

    /// 把手柄按键绑给标题设置手柄改键页里正在等待的动作。
    pub fn bind_pad(&mut self, button: PadButton) -> Vec<TitleAction> {
        if !self.in_settings {
            return vec![];
        }
        self.menu
            .bind_pad(button)
            .into_iter()
            .filter_map(|a| match a {
                crate::UiAction::SettingsChanged(s) => Some(TitleAction::SettingsChanged(s)),
                _ => None,
            })
            .collect()
    }

    pub(super) fn step_focus(&mut self, up: bool) {
        let count = TRIALS + 1;
        let step = if up { count - 1 } else { 1 };
        let mut i = self.focus.unwrap_or(if up { 0 } else { count - 1 });
        for _ in 0..count {
            i = (i + step) % count;
            if self.enabled(i) {
                self.focus = Some(i);
                break;
            }
        }
    }
}

impl TitleAction {
    /// 标题设置页里要原样交给宿主的界面动作。
    pub(super) fn forwarded(action: &crate::UiAction) -> Option<Self> {
        match action {
            crate::UiAction::PreviewSound { id, channel } => Some(Self::PreviewSound {
                id: id.clone(),
                channel: *channel,
            }),
            crate::UiAction::ShaderPack(intent) => Some(Self::ShaderPack(intent.clone())),
            crate::UiAction::Restart => Some(Self::Restart),
            _ => None,
        }
    }
}
