//! 设置里的「光影包」页和随包原生扩展的按文件授权框（决策 0021，Issue #7757）。
//!
//! 这里只有界面。宿主用 [`ShaderPackView`] 给出要显示的内容，界面只回传 [`PackIntent`]：
//! 目录读取、文件预检、加载模块和授权记录都归宿主，界面不碰磁盘，也不自己记录同意。
//! 宿主还没给内容时，页面按设置显示随游戏附带的包，导入相关按钮不可用并说明原因。
//!
//! 对宿主的约定：
//! - 授权框显示的就是 [`NativeLibrary`] 里的内容，[`PackIntent::Grant`] 原样带回其中的
//!   `digest`。加载前宿主要核对摘要仍对应将要加载的文件，对不上就不加载。
//! - 视图更新后摘要变了，开着的授权框会关掉，玩家要重新查看。
//! - 只有 [`PackIntent::Grant`] 表示同意。关闭授权框和按 Esc 不回传任何东西。

mod body;
mod consent;
mod defaults;
mod dialog;
mod draw;
mod editor;
mod events;
mod fields;
mod intent;
mod layout;
mod sidebar;
#[cfg(test)]
mod tests;
mod view;

pub use editor::{AfterGrant, ConfigAction, EditorUpdate, PackForm, Parameter, ParameterGroup};
pub use intent::{GrantScope, PackIntent};
pub use view::{
    Availability, Change, ChangeKind, Effect, FileRole, GrantState, LibraryUse, NativeFile,
    NativeLibrary, PackRow, PackStatus, Publisher, ShaderPackView,
};

use crate::settings::Settings;
use crate::ui_audio::UiSound;

/// 详情里的页签。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    /// 效果与参数。
    #[default]
    Effects,
    /// 二进制与授权。
    Native,
    /// 诊断。
    Diagnostics,
}

/// 页面上能点、能用键盘聚焦的东西。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Target {
    Add,
    Refresh,
    Done,
    /// 列表里的一个包。
    Row(String),
    /// 窄窗口里从详情回到列表。
    ListBack,
    Tab(Tab),
    Use,
    Unregister,
    Locate,
    Recheck,
    /// 打开某份主库的授权框。
    Group(usize),
    Config(ConfigAction),
    Field(String, fields::Part),
    Review(String),
    Revoke(Option<String>),
    RevokeAll,
}

/// 开着的授权框。
#[derive(Debug)]
pub(crate) struct Dialog {
    pub(crate) pack: String,
    pub(crate) library: String,
    /// 打开时看到的摘要。视图里的摘要变了就关掉授权框。
    pub(crate) digest: String,
    /// 聚焦的按钮，默认第一个，也就是不允许。
    pub(crate) focus: usize,
    pub(crate) scroll: usize,
    /// 用鼠标打开时点的位置。原地再点一下不算同意，免得连点直接放行。
    pub(crate) after: Option<AfterGrant>,
    pub(crate) opened_at: Option<(f32, f32)>,
}

/// 页面的一次输入结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PageOutcome {
    None,
    /// 改了设置（只有切回内置包这一种）。
    Changed,
    Intent(PackIntent),
    Back,
}

/// 光影包页的状态。
#[derive(Debug, Default)]
pub struct ShaderPackPage {
    /// 宿主给的内容；`None` 时按设置拼出只有内置包的内容。
    host: Option<ShaderPackView>,
    editor: editor::Editor,
    /// 详情里看的包；`None` 时看已选择的那个。
    looking: Option<String>,
    tab: Tab,
    /// 窄窗口里正在看详情。
    detail: bool,
    focus: Option<Target>,
    list_scroll: usize,
    body_scroll: usize,
    dialog: Option<Dialog>,
    /// 页面底部的一句话。
    note: String,
    sounds: Vec<UiSound>,
}

impl ShaderPackPage {
    /// 换上宿主给的内容。开着的授权框对应的文件变了或不在了，就关掉它。
    pub fn set_view(&mut self, view: ShaderPackView) {
        self.host = Some(view);
        let stale = self.dialog.as_ref().is_some_and(|d| {
            let library = self
                .host
                .as_ref()
                .and_then(|v| v.library(&d.pack, &d.library));
            library.is_none_or(|l| l.digest != d.digest)
        });
        if stale {
            self.dialog = None;
            self.note = crate::i18n::tr("shaderpack.note.changed");
        }
    }

    /// 从设置页进来时回到列表，丢掉上次的焦点和提示。
    pub(crate) fn open(&mut self) {
        self.looking = None;
        self.editor.group = 0;
        self.editor.pressed = None;
        self.editor.pointer = None;
        self.tab = Tab::default();
        self.detail = false;
        self.focus = None;
        self.list_scroll = 0;
        self.body_scroll = 0;
        self.dialog = None;
        if self.editor.selected.is_none() {
            self.note.clear();
        }
    }

    /// 取出并清空待播放的音效。
    pub(crate) fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 当前要显示的内容。
    pub(crate) fn view(&self, s: &Settings) -> ShaderPackView {
        self.host.clone().unwrap_or_else(|| defaults::view(s))
    }

    /// 详情里看的包。
    pub(crate) fn looking<'a>(
        &self,
        view: &'a ShaderPackView,
        s: &Settings,
    ) -> Option<&'a PackRow> {
        let key = self.looking.as_deref().unwrap_or_else(|| self.selected(s));
        view.packs
            .iter()
            .find(|p| p.key == key)
            .or_else(|| view.packs.first())
    }
}
