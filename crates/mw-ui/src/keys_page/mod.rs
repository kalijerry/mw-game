//! 设置里的“按键”页：上面一张键盘图，下面是动作列表。
//!
//! 页签按场景分。键盘图按所选场景上色：本场景、继承自下层、全局保留、冲突；
//! 点一个键只看绑在它上面的动作。列表可按搜索词、只看冲突筛选。
//! 点键位后按下新键（Delete、退格也能绑），Esc 取消，解绑用行尾按钮。

mod board;
mod board_draw;
mod draw;
mod draw_list;
mod events;
mod layout;
mod tabs;

use tabs::{Row, Tab, TABS};

/// 页面请宿主做的事：方案文件由客户端读写，界面不碰磁盘。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeymapRequest {
    /// 把当前方案写到文件。
    Export,
    /// 从文件读入方案。
    Import,
}

/// 按键页的状态。
#[derive(Debug, Default)]
pub struct KeysPage {
    pub(crate) tab: Tab,
    pub(crate) search: String,
    pub(crate) search_focus: bool,
    pub(crate) only_conflicts: bool,
    /// 在键盘图上点中的键。
    pub(crate) key_filter: Option<&'static str>,
    pub(crate) scroll: usize,
    /// 正在等待新键的动作 id。
    pub listening: Option<String>,
    /// 最近一次操作的提示。
    pub note: String,
    /// 是否展示配方查询键（仅在配方查询面板启用时显示）。
    pub show_recipes: bool,
    /// 键盘/手柄焦点：先是列表里的动作，后面接底部按钮。
    pub(crate) focus: Option<usize>,
    pub(crate) request: Option<KeymapRequest>,
}

impl KeysPage {
    pub(crate) fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.scroll = 0;
        self.listening = None;
        self.key_filter = None;
    }

    /// 搜索框是否在接收文字。
    pub fn typing(&self) -> bool {
        self.search_focus
    }

    /// Esc：先取消等待新键，再退出搜索；都没有时返回 `false`，由菜单退回上一页。
    pub fn cancel(&mut self) -> bool {
        if self.listening.take().is_some() {
            return true;
        }
        if self.search_focus || self.key_filter.is_some() {
            self.search_focus = false;
            self.search.clear();
            self.key_filter = None;
            self.scroll = 0;
            return true;
        }
        false
    }
}
