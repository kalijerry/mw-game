//! 库网合成终端窗口：钢板外壳里一块物品网格，左侧栏切栏目与排序，顶部搜索，右侧滚动条，
//! 下面是玩家背包与快捷栏。
//!
//! 界面不认识库网。它只显示调用方给的 [`VaultRow`]，把玩家的查询条件和取放意图
//! 作为 [`UiAction`] 交出去；外壳重新查询后用 [`VaultScreen::set_rows`] 换上新条目。
//! 点一格取出一组（右键半组、Shift 全部），滚轮按行翻页。
//! 背包格和别的窗口一样能点、能拖；拿着东西点网格就存进去，Shift 点背包格整堆直接存。

mod bag;
mod click;
mod craft;
mod dispatch;
mod dispatch_types;
mod draw;
mod fill;

use std::collections::{BTreeMap, BTreeSet, HashMap};

use mw_items::fill_plan::SlotDeficit;
use mw_items::{ItemRegistry, PlayerInv};

pub use dispatch::{DispatchRow, DispatchTargetPreview, VaultDispatchPreview, VaultOrderDispatch};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 终端显示的一格库存。流体的数量单位是毫升。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultRow {
    pub key: u32,
    pub fluid: bool,
    pub name: String,
    pub count: u64,
    pub craftable: bool,
}

/// 合成区当前摆放能做出的东西，由外壳按配方和网络库存算出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VaultPreview {
    pub item: u32,
    pub count: u32,
    /// 网络里的材料够做一份。
    pub ready: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultTab {
    Both,
    Items,
    Fluids,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultSort {
    Name,
    Count,
}

/// 玩家当前的查询条件，改变时交给外壳。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VaultQuery {
    pub search: String,
    pub tab: VaultTab,
    pub sort: VaultSort,
    pub descending: bool,
}

/// 终端网络里物品盘的占用，显示在标题栏。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VaultDisks {
    pub disks: u32,
    pub used: u64,
    pub cap: u64,
    pub kinds: u32,
    pub kinds_cap: u32,
}

/// 网格每行的格数与最多可见行数；屏幕矮时行数减少。
pub const COLS: usize = 9;
pub const VISIBLE_ROWS: usize = 5;
const CELL: f32 = SLOT_SIZE;
const PITCH: f32 = CELL + 2.0;
const SIDE: f32 = 28.0;
/// 左侧栏按钮放得下两个字。
const SIDE_W: f32 = 44.0;
const BAR_W: f32 = 12.0;
const STACK: u64 = 64;
const BUCKET_ML: u64 = 1_000;
/// 左侧栏里打开订单进度的按钮。
const JOBS_BUTTON: usize = 4;

pub struct VaultScreen {
    pub query: VaultQuery,
    rows: Vec<VaultRow>,
    /// 网格顶端的行号。
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    /// 合成区 3×3 的摆放，只记物品编号，不占真实物品。
    pattern: [Option<u32>; 9],
    /// 中键从网络格里选中的物品，点合成格时放下。
    ghost: Option<u32>,
    preview: Option<VaultPreview>,
    /// 网格实际可见的行数。
    lines: usize,
    disks: VaultDisks,
    /// 可选的流体标识映射（`key -> fluid_key`），用于复用同源液色表绘制真实液色。
    fluid_keys: HashMap<u32, String>,
    bag: bag::Bag,
    search_focused: bool,
    sounds: Vec<UiSound>,
    /// 未过滤的完整库网现货与蓝图集合，供 `+` 填料与 BOM 派单使用。
    catalog_stock: BTreeMap<u32, u64>,
    catalog_craftables: BTreeSet<u32>,
    /// `+` 填料后在合成格上高亮显示的缺料虚影槽位。
    fill_deficits: Vec<SlotDeficit>,
    /// `Shift+` 填料后记录的可批次数提示。
    pending_batches: Option<u32>,
    /// BOM 工单一键派发状态与预演确认弹窗。
    dispatch: VaultOrderDispatch,
}

impl VaultScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    /// `capacity` 是玩家主背包的格数。
    pub fn new(size: (f32, f32), rows: Vec<VaultRow>, capacity: usize) -> Self {
        let w = 2.0 * PAD + COLS as f32 * PITCH - 2.0 + 6.0 + BAR_W;
        let fixed = 58.0 - 2.0 + 8.0 + craft::AREA_H + bag::height(capacity) + PAD;
        let fit = ((size.1 - fixed - 8.0) / PITCH).floor().max(0.0) as usize;
        let lines = fit.clamp(2, VISIBLE_ROWS);
        let h = fixed + lines as f32 * PITCH;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let (catalog_stock, catalog_craftables) = fill::catalog_from_rows(&rows);
        Self {
            query: VaultQuery {
                search: String::new(),
                tab: VaultTab::Both,
                sort: VaultSort::Name,
                descending: false,
            },
            rows,
            first: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
            pattern: [None; 9],
            ghost: None,
            preview: None,
            lines,
            disks: VaultDisks::default(),
            fluid_keys: HashMap::new(),
            bag: bag::Bag::new(rect, capacity),
            search_focused: false,
            sounds: Vec::new(),
            catalog_stock,
            catalog_craftables,
            fill_deficits: Vec::new(),
            pending_batches: None,
            dispatch: VaultOrderDispatch::default(),
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(super) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    /// 搜索框是否拥有输入焦点。
    pub fn is_search_focused(&self) -> bool {
        self.search_focused
    }

    pub fn set_disks(&mut self, disks: VaultDisks) {
        self.disks = disks;
    }

    /// 网格可见行数。
    pub fn visible_rows(&self) -> usize {
        self.lines
    }

    pub fn set_rows(&mut self, rows: Vec<VaultRow>) {
        self.rows = rows;
        self.first = self.first.min(self.max_first());
    }

    pub fn rows(&self) -> &[VaultRow] {
        &self.rows
    }

    fn total_rows(&self) -> usize {
        self.rows.len().div_ceil(COLS)
    }

    fn max_first(&self) -> usize {
        self.total_rows().saturating_sub(self.lines)
    }

    /// 搜索框。
    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + 100.0,
            self.rect.y + 30.0,
            self.rect.w - 100.0 - PAD,
            22.0,
        )
    }

    /// 左侧栏第 `i` 个按钮：0 栏目、1 排序字段、2 升降序。
    pub fn side_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x - SIDE_W - 6.0,
            self.rect.y + 30.0 + i as f32 * (SIDE + 6.0),
            SIDE_W,
            SIDE,
        )
    }

    /// 可见网格里第 `i` 格（行优先）。
    pub fn cell_rect(&self, i: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + (i % COLS) as f32 * PITCH,
            self.rect.y + 58.0 + (i / COLS) as f32 * PITCH,
            CELL,
            CELL,
        )
    }

    fn track(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - BAR_W,
            self.rect.y + 58.0,
            BAR_W,
            self.lines as f32 * PITCH - 2.0,
        )
    }

    /// 网络物品网格所占的区域；拿着东西点这里就存进去。
    pub fn grid_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 58.0,
            COLS as f32 * PITCH - 2.0,
            self.lines as f32 * PITCH - 2.0,
        )
    }

    fn row_at(&self, i: usize) -> Option<&VaultRow> {
        self.rows.get(self.first * COLS + i)
    }

    fn changed(&self) -> Vec<UiAction> {
        vec![UiAction::VaultQuery(self.query.clone())]
    }

    pub fn event(
        &mut self,
        ev: &UiEvent,
        items: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let UiEvent::Move { x, y } = *ev {
            self.pointer = (x, y);
        }
        if let Some(actions) = self.dispatch_modal_event(ev) {
            return actions;
        }
        if let Some((button, _)) = ev.press_info() {
            if self.update_search_focus(button) {
                return vec![];
            }
        }
        if let Some(actions) = self.bag_event(ev, items, player) {
            return actions;
        }
        self.handle_panel_event(ev, items, player)
    }
}
