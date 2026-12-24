//! 路标新建弹窗（B 键）与路标管理列表（U 键）的状态与入口。
//! 执行在 `exec.rs`，排序/筛选/命名在 `logic.rs`，新建弹窗在 `create.rs`，列表在 `draw.rs` 与 `row.rs`。

mod create;
mod draw;
mod exec;
pub(super) mod logic;
mod panels;
mod row;

use super::Overlay;
use egui::Rect;
use logic::next_free_name;
use mw_world::Coord;
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

/// 路标管理列表的排序方式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SortBy {
    /// 按路标编号升序。
    #[default]
    Id,
    /// 按名称字典序（不区分大小写）。
    Name,
    /// 按与玩家的水平距离升序（当前维度优先）。
    Distance,
    /// 按颜色编号升序。
    Color,
}

/// 路标管理列表的维度筛选。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum DimFilter {
    /// 显示全部维度。
    #[default]
    All,
    /// 仅当前维度。
    Current,
    /// 仅指定维度。
    Only(String),
}

/// 由键盘触发、需等待当前玩家/地图中心位置解析后再打开新建弹窗的请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WpPending {
    CreateAtPlayer,
    CreateAtMapCenter,
}

/// 新建路标弹窗的草稿。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WpDraft {
    pub name: String,
    pub pos: [Coord; 3],
    pub dim: String,
    pub color: u8,
    pub enabled: bool,
    pub global: bool,
    pub group: String,
    pub error: Option<String>,
}

/// 当前打开的路标界面。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum WpPanel {
    #[default]
    Closed,
    Create(WpDraft),
    List,
}

/// 界面上触发的一次瞬时操作（绘制只拿到 `&Overlay`，帧末统一执行）。
#[derive(Clone, Debug)]
pub(super) enum WpAct {
    Create(WpDraft),
    CancelCreate,
    Close,
    OpenCreate,
    ToggleEnable {
        dim: String,
        name: String,
        on: bool,
    },
    ToggleGlobal {
        dim: String,
        name: String,
        global: bool,
    },
    SetColor {
        dim: String,
        name: String,
        color: u8,
    },
    Rename {
        dim: String,
        old: String,
        new: String,
    },
    Delete(Vec<(String, String)>),
    BatchEnable(Vec<(String, String)>, bool),
    BatchGlobal(Vec<(String, String)>, bool),
    BatchColor(Vec<(String, String)>, u8),
    SetGroup {
        dim: String,
        name: String,
        group: String,
    },
    BatchGroup(Vec<(String, String)>, String),
    RequestShare {
        dim: String,
        name: String,
    },
    ConfirmShare {
        dim: String,
        name: String,
    },
    CancelShare,
    AcceptShared(usize),
    DismissShared(usize),
    Focus {
        dim: String,
        pos: [Coord; 3],
    },
}

/// 帧末反馈给窗口层的路标界面结果。
#[derive(Debug, Default)]
pub struct WpOutcome {
    pub note: Option<String>,
}

/// 可在绘制阶段原地更新的路标界面内部状态。
#[derive(Default)]
pub(super) struct WpView {
    pub panel: WpPanel,
    pub sort: SortBy,
    pub dim_filter: DimFilter,
    pub search: String,
    pub search_focused: bool,
    /// 已勾选的路标 `(维度, 名称)`。
    pub picked: BTreeSet<(String, String)>,
    /// 行内改名状态 `(维度, 原名, 草稿)`。
    pub editing: Option<(String, String, String)>,
    /// 行内分组编辑状态 `(维度, 路标名, 分组草稿)`。
    pub group_editing: Option<(String, String, String)>,
    /// 正在展开行内调色板的行 `(维度, 名称)`。
    pub color_row: Option<(String, String)>,
    /// 批量调色板是否展开。
    pub batch_color_open: bool,
    /// 批量分组编辑器是否展开及其草稿。
    pub batch_group_open: bool,
    pub batch_group_draft: String,
    pub batch_group_focused: bool,
    /// 隐私模式开启时等待确认分享的路标 `(维度, 名称)`。
    pub share_confirm: Option<(String, String)>,
    /// 是否展开「收到的分享」列表。
    pub shared_open: bool,
    /// 若是从管理列表点了「新建」，取消或完成后回到列表。
    pub return_to_list: bool,
}

/// 路标弹窗与管理列表的持久界面状态。
#[derive(Default)]
pub struct WpUiState {
    pub pending: Option<WpPending>,
    pub(super) view: RefCell<WpView>,
    pub(super) acts: RefCell<Vec<WpAct>>,
    pub(super) rect: Cell<Option<Rect>>,
    pub(super) death_history_toggle: Cell<bool>,
    pub(super) share_outbox: RefCell<Vec<String>>,
    pub(super) pending_note: RefCell<Option<String>>,
    pub(super) pending_group_filter: RefCell<Option<Option<String>>>,
    pub(super) shared_inbox: Vec<super::wp_share::SharedEntry>,
}

impl WpUiState {
    pub fn is_open(&self) -> bool {
        !matches!(self.view.borrow().panel, WpPanel::Closed)
    }

    pub fn is_typing(&self) -> bool {
        let v = self.view.borrow();
        matches!(v.panel, WpPanel::Create(_))
            || v.editing.is_some()
            || v.group_editing.is_some()
            || v.batch_group_focused
            || v.search_focused
    }
}

impl Overlay {
    /// 正在新建弹窗、行内改名或搜索框里输入。
    pub fn wp_ui_typing(&self) -> bool {
        self.wp_ui.is_typing()
    }

    /// 取出并清除本帧点击「保留死亡历史」开关产生的切换请求。
    pub(crate) fn take_death_history_toggle(&self) -> bool {
        self.wp_ui.death_history_toggle.replace(false)
    }

    /// 打开路标管理列表（U 键）。
    pub fn open_waypoint_list(&mut self) {
        self.close_map_menu();
        self.wp_ui.pending = None;
        let v = self.wp_ui.view.get_mut();
        v.panel = WpPanel::List;
        v.editing = None;
        v.group_editing = None;
        v.color_row = None;
        v.batch_color_open = false;
        v.batch_group_open = false;
        v.batch_group_focused = false;
        v.share_confirm = None;
        v.return_to_list = false;
        v.search_focused = false;
    }

    /// 在指定位置和维度打开新建路标弹窗。
    pub fn open_waypoint_create_at(&mut self, pos: [Coord; 3], dim: String, return_to_list: bool) {
        self.close_map_menu();
        self.wp_ui.pending = None;
        let name = next_free_name(&self.waypoints.all_marks(), &dim);
        let group = self
            .map
            .group_filter
            .clone()
            .filter(|g| !g.is_empty())
            .unwrap_or_default();
        let v = self.wp_ui.view.get_mut();
        v.panel = WpPanel::Create(WpDraft {
            name,
            pos,
            dim,
            color: 7,
            enabled: true,
            global: true,
            group,
            error: None,
        });
        v.editing = None;
        v.group_editing = None;
        v.color_row = None;
        v.return_to_list = return_to_list;
        v.search_focused = false;
    }

    /// 关闭路标界面（或从新建弹窗/行内改名退回一步）。返回是否处理了。
    pub fn wp_ui_back(&mut self) -> bool {
        let v = self.wp_ui.view.get_mut();
        if v.editing.take().is_some() || v.group_editing.take().is_some() {
            return true;
        }
        if v.share_confirm.take().is_some() {
            return true;
        }
        if matches!(v.panel, WpPanel::Create(_)) && v.return_to_list {
            v.panel = WpPanel::List;
            v.return_to_list = false;
            return true;
        }
        self.close_wp_ui()
    }

    /// 立即关闭路标弹窗和管理列表。
    pub fn close_wp_ui(&mut self) -> bool {
        self.wp_ui.rect.set(None);
        self.wp_ui.acts.get_mut().clear();
        let v = self.wp_ui.view.get_mut();
        v.editing = None;
        v.group_editing = None;
        v.color_row = None;
        v.batch_color_open = false;
        v.batch_group_open = false;
        v.batch_group_focused = false;
        v.share_confirm = None;
        v.return_to_list = false;
        v.search_focused = false;
        let was_open = !matches!(v.panel, WpPanel::Closed);
        v.panel = WpPanel::Closed;
        was_open
    }
}
