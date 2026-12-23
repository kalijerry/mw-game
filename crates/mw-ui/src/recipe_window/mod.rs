//! 配方窗口：叠在当前窗口上，按加工方式分页签，每页上下两张配方卡。
//! 点卡片里的材料或液体接着查，支持 64 步前后双向历史与工位全配方列表。

mod draw;
mod events;
mod header;
pub mod history;
mod layout;
mod model;
mod names;
mod tip;

use mw_items::ItemId;

use crate::ui_audio::UiSound;

pub(crate) use draw::draw;
pub(crate) use events::Hit;
pub use history::{LookupHistory, MAX_HISTORY};
pub use model::{Card, Cell, Page};
pub(crate) use names::{fluid_color, fluid_name, station_name};

/// 每页的配方卡数。
pub const PER_PAGE: usize = 2;

/// 窗口在查什么。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// 物品：`uses` 为假看怎么做，为真看能用来做什么。
    Item { item: ItemId, uses: bool },
    /// 液体，含义同上。
    Fluid { key: String, uses: bool },
    /// 全部流体配方。
    AllFluids,
    /// 指定加工工位注册的全部配方（`crafting` 表示合成格）。
    Station { station: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct View {
    target: Target,
    category: usize,
    page: usize,
}

/// 配方窗口的状态；没有查任何东西时不显示。
#[derive(Debug, Default)]
pub struct RecipeWindow {
    history: LookupHistory<View>,
    sounds: Vec<UiSound>,
}

impl RecipeWindow {
    /// 取出并清空配方窗口产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    pub fn is_open(&self) -> bool {
        self.history.current().is_some()
    }

    pub fn target(&self) -> Option<&Target> {
        self.history.current().map(|v| &v.target)
    }

    /// 是否存在可后退的历史步骤。
    pub fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    /// 是否存在可前进的历史步骤。
    pub fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }

    /// 返回 `(后退步数, 前进步数)`。
    pub fn history_depths(&self) -> (usize, usize) {
        self.history.depths()
    }

    /// 查一个新目标；原来的记进历史并截断前进分支。
    pub fn open(&mut self, target: Target) {
        if self.target() == Some(&target) {
            return;
        }
        self.history.push(View {
            target,
            category: 0,
            page: 0,
        });
    }

    /// 打开指定加工工位的全部配方分页列表。
    pub fn open_station(&mut self, station: impl Into<String>) {
        let station = station.into();
        if !station.is_empty() {
            self.open(Target::Station { station });
        }
    }

    /// 回到上一步；没有上一步就关掉窗口。
    pub fn go_back(&mut self) {
        if !self.history.go_back() {
            self.history.clear();
        }
    }

    /// 前进到下一步；无前进历史时返回 `false`。
    pub fn go_forward(&mut self) -> bool {
        self.history.go_forward()
    }

    pub fn close(&mut self) {
        self.history.clear();
    }

    /// 换页签，首尾相接。
    pub(crate) fn step_category(&mut self, step: i32, total: usize) {
        if let Some(v) = self.history.current_mut() {
            v.category = wrap(v.category, step, total);
            v.page = 0;
        }
    }

    pub(crate) fn set_category(&mut self, i: usize) {
        if let Some(v) = self.history.current_mut() {
            (v.category, v.page) = (i, 0);
        }
    }

    pub(crate) fn step_page(&mut self, step: i32, total: usize) {
        if let Some(v) = self.history.current_mut() {
            v.page = wrap(v.page, step, total);
        }
    }
}

fn wrap(at: usize, step: i32, total: usize) -> usize {
    if total == 0 {
        return 0;
    }
    (at.min(total - 1) as i32 + step).rem_euclid(total as i32) as usize
}
