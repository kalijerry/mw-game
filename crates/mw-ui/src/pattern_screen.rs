//! 工艺卡编码终端：上面挑物品或流体，下面摆输入和产物（支持超过 9 种料与流体），写成工艺卡。
//!
//! 界面不认识配方和库网。摆放变了交出 [`UiAction::PatternEdit`]，外壳算好合成成品后用
//! [`PatternScreen::set_status`] 换上；点“写入”交出 [`UiAction::PatternWrite`]。
//! 加工模式下可在额外输入/产物栏与流体输入/产物栏追加条目，滚轮调数量或毫升（Shift 加大步长），右键移除。

pub(crate) mod draw;
mod events;
mod fill;
mod layout;
mod strip;
mod tip;

pub(crate) use layout::*;
use mw_items::lookup::search;
use mw_items::{ItemId, ItemRegistry, Recipe};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::recipe_window::{fluid_name, Card as RecipeCard, Cell as RecipeCell};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 一个格子：物品编号与数量。
pub type PatternCell = Option<(u32, u32)>;

/// 终端里摆好的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternCells {
    pub processing: bool,
    pub inputs: [PatternCell; 9],
    /// 仅加工模式使用，第一项是主产物。
    pub outputs: [PatternCell; 3],
    /// 加工模式下超过 9 格的额外物品输入：（物品编号，数量）。
    pub extra_inputs: Vec<(u32, u32)>,
    /// 加工模式下超过 3 格的额外物品输出：（物品编号，数量）。
    pub extra_outputs: Vec<(u32, u32)>,
    /// 加工模式的流体输入：（流体登记键，毫升）。
    pub fluid_inputs: Vec<(String, u32)>,
    /// 加工模式的流体输出：（流体登记键，毫升）。
    pub fluid_outputs: Vec<(String, u32)>,
}

/// 外壳给的状态：合成成品、空白卡数量、上次写卡的提示。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PatternStatus {
    pub result: Option<(u32, u32)>,
    pub blanks: u64,
    pub message: String,
}

pub(crate) const MAX_COUNT: u32 = 4096;
pub(crate) const MAX_EXTRA_CELLS: usize = 64;
pub(crate) const DEFAULT_FLUID_ML: u32 = 1_000;
pub(crate) const MAX_FLUID_ML: u32 = 1_000_000;

pub struct PatternScreen {
    cells: PatternCells,
    status: PatternStatus,
    search: String,
    search_focused: bool,
    found: Vec<ItemId>,
    fluids: Vec<String>,
    found_fluids: Vec<String>,
    picker_fluid: bool,
    first: usize,
    extra_in_offset: usize,
    extra_out_offset: usize,
    fluid_in_offset: usize,
    fluid_out_offset: usize,
    ghost: Option<u32>,
    ghost_fluid: Option<String>,
    shift: bool,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl PatternScreen {
    pub fn new(size: (f32, f32), items: &ItemRegistry, status: PatternStatus) -> Self {
        let rect = Rect::new(
            ((size.0 - PANEL_W) / 2.0).floor().max(0.0),
            ((size.1 - PANEL_H) / 2.0).floor().max(0.0),
            PANEL_W,
            PANEL_H,
        );
        Self {
            cells: PatternCells::default(),
            status,
            search: String::new(),
            search_focused: false,
            found: search(items, ""),
            fluids: Vec::new(),
            found_fluids: Vec::new(),
            picker_fluid: false,
            first: 0,
            extra_in_offset: 0,
            extra_out_offset: 0,
            fluid_in_offset: 0,
            fluid_out_offset: 0,
            ghost: None,
            ghost_fluid: None,
            shift: false,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 注入可选择的流体登记键清单（按搜索词同步过滤）。
    pub fn set_fluids(&mut self, mut fluids: Vec<String>) {
        fluids.sort();
        fluids.dedup();
        self.fluids = fluids;
        self.refilter_fluids();
    }

    /// 当前选择器是否在挑选流体。
    pub fn picker_fluid(&self) -> bool {
        self.picker_fluid
    }

    /// 搜索框是否拥有输入焦点。
    pub fn is_search_focused(&self) -> bool {
        self.search_focused
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 当前摆放是否满足写卡条件。
    pub(crate) fn is_ready(&self) -> bool {
        if self.cells.processing {
            let has_in = self.cells.inputs.iter().any(Option::is_some)
                || !self.cells.extra_inputs.is_empty()
                || !self.cells.fluid_inputs.is_empty();
            let has_out = self.cells.outputs.iter().any(Option::is_some)
                || !self.cells.extra_outputs.is_empty()
                || !self.cells.fluid_outputs.is_empty();
            has_in && has_out
        } else {
            self.status.result.is_some()
        }
    }

    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    pub fn cells(&self) -> &PatternCells {
        &self.cells
    }

    pub fn status(&self) -> &PatternStatus {
        &self.status
    }

    pub fn set_status(&mut self, status: PatternStatus) {
        self.status = status;
    }

    pub(crate) fn changed(&mut self) -> Vec<UiAction> {
        self.status.result = None;
        self.status.message.clear();
        vec![UiAction::PatternEdit(Box::new(self.cells.clone()))]
    }

    pub(crate) fn refilter(&mut self, items: &ItemRegistry) {
        self.found = search(items, &self.search);
        self.refilter_fluids();
        self.first = 0;
    }

    fn refilter_fluids(&mut self) {
        if self.search.is_empty() {
            self.found_fluids = self.fluids.clone();
            return;
        }
        let mut hits: Vec<_> = self
            .fluids
            .iter()
            .filter_map(|k| {
                let rank = mw_items::pinyin::match_name_or_key(&fluid_name(k), k, &self.search)?;
                Some((rank, k))
            })
            .collect();
        hits.sort_by_key(|&(rank, k)| (rank, k.as_str()));
        self.found_fluids = hits.into_iter().map(|(_, k)| k.clone()).collect();
    }

    pub(crate) fn max_first(&self) -> usize {
        let len = if self.picker_fluid {
            self.found_fluids.len()
        } else {
            self.found.len()
        };
        len.div_ceil(COLS).saturating_sub(PICK_ROWS)
    }

    pub(crate) fn hit(&self, n: usize, rect: impl Fn(usize) -> Rect) -> Option<usize> {
        let (x, y) = self.pointer;
        (0..n).find(|&i| rect(i).contains(x, y))
    }

    /// 鼠标下的固定格：输入在前，加工模式的产物在后。
    pub(crate) fn cell_at(&mut self) -> Option<&mut PatternCell> {
        if let Some(i) = self.hit(9, |i| self.input_rect(i)) {
            return Some(&mut self.cells.inputs[i]);
        }
        if !self.cells.processing {
            return None;
        }
        let i = self.hit(3, |i| self.output_rect(i))?;
        Some(&mut self.cells.outputs[i])
    }
}

#[cfg(test)]
mod tests;
