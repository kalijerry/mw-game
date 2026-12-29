//! 站点页：支持六大专题布局（能源核电、分层蓝图、农牧生物、谐质研究、村民交易与通用基座）。
//!
//! 界面不认识站点规则。外壳给出脱敏视图数据或已本地化的行与按钮文字，点按钮只回报序号
//! （[`UiAction::SitePress`]），页面不关，外壳执行后重新摆页。

mod bag;
mod bio;
mod blueprint;
mod blueprint_layout;
mod chrome;
mod console;
mod console_layout;
mod console_model;
mod draw;
mod essence;
mod events;
mod flow;
mod general;
pub mod model;
mod power;
mod power_layout;
mod trade;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fixtures;
#[cfg(test)]
mod tests_layouts;
#[cfg(test)]
mod tests_trade;

pub use console_model::{Cell, ChoiceOption, ChoiceRow, ConsoleView, Meter};
pub use model::{
    essence_color, BioCard, BioFactor, BioView, BlueprintItem, BlueprintView, EssenceChip,
    EssenceView, GeneralView, PowerUnitView, PowerView, ResearchNode, ResearchNodeState,
    SiteLayout, SiteView, TradeOfferView, TradeSide, TradeView,
};

use crate::draw::Rect;
use crate::machine::Tone;
use crate::site_diagram::Layer;
use crate::tokens::Breakpoint;
use crate::ui_audio::UiSound;
use crate::widgets::SegmentedState;

const ROW_H: f32 = 20.0;
const BTN_H: f32 = 26.0;
const GAP: f32 = 4.0;
const BAR_W: f32 = 8.0;
const MIN_ROWS: usize = 4;
const ROWS_BY_DIAGRAM: usize = 8;
const ONE_COLUMN: usize = 10;
const WIDE: f32 = 460.0;
const WIDTH: f32 = 360.0;

pub struct SiteScreen {
    pub(super) title: String,
    pub(super) rows: Vec<String>,
    /// 每行状态的性质；缺省或 [`Tone::Quiet`] 的行不画色块。
    pub(super) tones: Vec<Tone>,
    pub(super) layers: Vec<Layer>,
    /// 通用基座分层图一格画多大。
    pub(super) cell: f32,
    pub(super) buttons: Vec<String>,
    /// 开头这么多个按钮是盘面格子，排成正方形。
    pub(super) grid: usize,
    pub(super) rect: Rect,
    /// 通用基座一屏显示的行数，以及第一行的序号。
    pub(super) shown: usize,
    pub(super) first: usize,
    pub(super) size: (f32, f32),
    pub(super) pointer: (f32, f32),
    pub(super) focus: Option<usize>,
    pub(super) dragging_scroll: bool,
    pub(super) sounds: Vec<UiSound>,
    /// 专题布局视图（默认退回 `General`）。
    pub(super) view: SiteView,
    /// 蓝图专题交互状态：单层/全览模式、当前层、缺料滚动偏移与紧凑模式页签。
    pub(super) bp_single: bool,
    pub(super) bp_layer: usize,
    pub(super) bp_scroll: usize,
    pub(super) bp_tab: SegmentedState,
    pub(super) bp_mode_seg: SegmentedState,
    /// 其余专题的辅助滚动偏移。
    pub(super) sub_scroll: usize,
    /// 控制台版面当前页签。
    pub(super) tab: usize,
    /// 窗口下方的背包；有它时 `size` 只剩上半部分。
    pub(super) bag: Option<Box<bag::SiteBag>>,
}

impl SiteScreen {
    pub fn new(size: (f32, f32), title: String, rows: Vec<String>, buttons: Vec<String>) -> Self {
        let (rect, shown) = general::layout(size, rows.len(), buttons.len(), 0);
        Self {
            title,
            rows,
            tones: Vec::new(),
            layers: Vec::new(),
            cell: 0.0,
            buttons,
            grid: 0,
            rect,
            shown,
            first: 0,
            size,
            pointer: (0.0, 0.0),
            focus: None,
            dragging_scroll: false,
            sounds: Vec::new(),
            view: SiteView::default(),
            bp_single: true,
            bp_layer: 0,
            bp_scroll: 0,
            bp_tab: SegmentedState::new(0),
            bp_mode_seg: SegmentedState::new(0),
            sub_scroll: 0,
            tab: 0,
            bag: None,
        }
    }

    pub(super) fn breakpoint(&self) -> Breakpoint {
        Breakpoint::from_size(self.size.0, self.size.1)
    }

    pub fn layout_kind(&self) -> SiteLayout {
        self.view.layout()
    }

    pub fn selected_layer(&self) -> usize {
        self.bp_layer
    }

    pub fn blueprint_single_layer(&self) -> bool {
        self.bp_single
    }

    pub fn blueprint_tab(&self) -> usize {
        self.bp_tab.selected
    }

    /// 切换为指定专题视图并重算窗口几何。
    pub fn set_view(&mut self, view: SiteView) {
        if let SiteView::Blueprint(bp) = &view {
            let max_idx = bp.layers.len().saturating_sub(1);
            self.bp_single = bp.single_layer;
            self.bp_layer = bp.selected_layer.min(max_idx);
            self.bp_mode_seg.selected = usize::from(!self.bp_single);
            self.bp_mode_seg
                .slide
                .snap(self.bp_mode_seg.selected as f32);
        }
        self.view = view;
        self.relayout();
    }

    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn scrollbar_track(&self) -> Rect {
        general::scrollbar_track(self)
    }

    /// 把开头 `cells` 个按钮排成盘面。要在分层图之前调。
    pub(crate) fn set_grid(&mut self, cells: usize) {
        self.grid = cells.min(self.buttons.len());
        self.relayout();
    }

    pub(crate) fn set_tones(&mut self, tones: Vec<Tone>) {
        self.tones = tones;
    }

    /// 在文字行和按钮之间放一张分层图，窗口跟着变高并保持居中。
    pub(crate) fn set_layers(&mut self, layers: Vec<Layer>) {
        let text = self.rows_bottom() - self.rect.y - 28.0;
        let room = self.size.1 - (self.rect.h - text) - crate::theme::PAD;
        let least = self.rows.len().min(ROWS_BY_DIAGRAM + 1) as f32 * ROW_H;
        let width = self.rect.w - 2.0 * crate::theme::PAD;
        self.cell = crate::site_diagram::fit(&layers, width, room - least);
        let extra = crate::site_diagram::height(&layers, width, self.cell);
        self.layers = layers;
        self.shown = general::rows_in(room - extra, self.rows.len());
        self.first = self.first.min(self.rows.len().saturating_sub(self.shown));
        let shrunk = text - (self.rows_bottom() - self.rect.y - 28.0);
        self.rect.h += extra + crate::theme::PAD - shrunk;
        self.rect.y = ((self.size.1 - self.rect.h) / 2.0).floor().max(0.0);
        self.place_bag();
    }

    pub(super) fn relayout(&mut self) {
        match &self.view {
            SiteView::Power(v) => {
                self.rect = power_layout::panel_rect(self.size, v, self.buttons.len())
            }
            SiteView::Blueprint(v) => {
                self.rect = blueprint_layout::panel_rect(self.size, v, self.buttons.len())
            }
            SiteView::Bio(v) => self.rect = bio::panel_rect(self.size, v, self.buttons.len()),
            SiteView::Essence(v) => self.rect = essence::panel_rect(self.size, v, &self.buttons),
            SiteView::Trade(v) => self.rect = trade::panel_rect(self.size, v),
            SiteView::Console(v) => self.rect = console::panel_rect(self.size, v, self.tab),
            SiteView::General(_) => {
                (self.rect, self.shown) =
                    general::layout(self.size, self.rows.len(), self.buttons.len(), self.grid);
            }
        }
        self.place_bag();
    }

    pub(super) fn rows_bottom(&self) -> f32 {
        let lines = self.shown + usize::from(self.shown < self.rows.len());
        self.rect.y + 28.0 + lines as f32 * ROW_H
    }

    pub(crate) fn keep_pointer(&mut self, old: &Self) {
        self.pointer = old.pointer;
        if self.title == old.title {
            self.first = old.first.min(self.rows.len().saturating_sub(self.shown));
            self.focus = old.focus.filter(|&i| i <= self.buttons.len());
            self.sub_scroll = old.sub_scroll;
            self.tab = old.tab;
            if self.layout_kind() == old.layout_kind()
                && self.layout_kind() == SiteLayout::Blueprint
            {
                self.bp_single = old.bp_single;
                self.bp_mode_seg.selected = usize::from(!self.bp_single);
                self.bp_mode_seg
                    .slide
                    .snap(self.bp_mode_seg.selected as f32);
                self.bp_tab.selected = old.bp_tab.selected;
                self.bp_tab.slide.snap(self.bp_tab.selected as f32);
                self.bp_scroll = old.bp_scroll;
                if let SiteView::Blueprint(bp) = &self.view {
                    self.bp_layer = old.bp_layer.min(bp.layers.len().saturating_sub(1));
                }
            }
        }
    }

    /// 第 `i` 个按钮的矩形；序号等于按钮数时是“关闭”。
    pub fn button_rect(&self, i: usize) -> Rect {
        match &self.view {
            SiteView::Power(v) => power_layout::button_rect(self, v, i),
            SiteView::Blueprint(v) => blueprint_layout::button_rect(self, v, i),
            SiteView::Bio(v) => bio::button_rect(self, v, i),
            SiteView::Essence(v) => essence::button_rect(self, v, i),
            SiteView::Trade(v) => trade::button_rect(self, v, i),
            SiteView::Console(v) => console::button_rect(self, v, i),
            SiteView::General(_) => general::button_rect(self, i),
        }
    }
}
