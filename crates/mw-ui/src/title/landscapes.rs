//! 建档界面只使用宿主校验后提供的地形目录和定义摘要。

mod draw;

use super::create::CreatePage;
use super::create_options::OptionsModal;
use super::{EditionChoice, Title, WorldOptionsSelection, WorldPresetChoice};
use crate::draw::Rect;
use crate::ui_audio::UiSound;

/// 建档请求携带的稳定预设标识与已选定义摘要。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandscapeSelection {
    /// 带包命名空间的完整预设标识。
    pub id: String,
    /// 确认建档时与预览时使用同一份定义。
    pub digest: u64,
}

/// 一条可展示的地形包预设。界面不读取包文件，也不保存其生成规则。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LandscapeChoice {
    /// 建档需传回宿主的标识与摘要。
    pub selection: LandscapeSelection,
    /// 未安装翻译时显示的名称。
    pub name: String,
    /// 未安装翻译时显示的地形简介。
    pub description: String,
    /// 来源包。
    pub source: String,
    /// 当前是否允许用这份定义建档。
    pub available: bool,
}

const PAGE_SIZE: usize = 2;

impl Title {
    /// 替换地形包目录。保留选中项的标识与原摘要，条目消失或已变化时等待玩家重选。
    pub fn set_landscapes(&mut self, entries: Vec<LandscapeChoice>) {
        let modal = &mut self.create.options_modal;
        modal.landscapes = entries;
        modal.landscape_page = modal
            .selected_index(&self.create.world_options)
            .unwrap_or(0)
            / PAGE_SIZE;
    }
}

impl CreatePage {
    pub(super) fn landscape_problem(&self) -> Option<&'static str> {
        self.world_options.landscape.as_ref()?;
        if !self.can_pick_terrain() || self.edition == EditionChoice::Sky {
            return Some("ui.title.landscape_fixed");
        }
        self.options_modal.selection_problem(&self.world_options)
    }
}

impl OptionsModal {
    pub(super) fn has_landscapes(&self, opts: &WorldOptionsSelection) -> bool {
        !self.landscapes.is_empty() || opts.landscape.is_some()
    }

    fn selected_index(&self, opts: &WorldOptionsSelection) -> Option<usize> {
        let selected = opts.landscape.as_ref()?;
        self.landscapes
            .iter()
            .position(|l| l.selection.id == selected.id)
    }

    fn selection_problem(&self, opts: &WorldOptionsSelection) -> Option<&'static str> {
        let selected = opts.landscape.as_ref()?;
        match self.selected_index(opts).map(|i| &self.landscapes[i]) {
            Some(l) if l.available && l.selection == *selected => None,
            Some(l) if l.available => Some("ui.title.landscape_changed"),
            _ => Some("ui.title.landscape_missing"),
        }
    }

    pub(super) fn pick_landscape(
        &mut self,
        index: usize,
        opts: &mut WorldOptionsSelection,
        sounds: &mut Vec<UiSound>,
    ) {
        if let Some(l) = self.landscapes.get(index).filter(|l| l.available) {
            opts.preset = WorldPresetChoice::Standard;
            opts.landscape = Some(l.selection.clone());
            self.landscape_page = index / PAGE_SIZE;
            sounds.push(UiSound::Tab);
        } else {
            sounds.push(UiSound::Denied);
        }
    }

    pub(super) fn step_preset(
        &mut self,
        forward: bool,
        opts: &mut WorldOptionsSelection,
        sounds: &mut Vec<UiSound>,
    ) {
        let fixed = &WorldPresetChoice::ALL;
        let count = fixed.len() + self.landscapes.len();
        let mut index = self.selected_index(opts).map_or_else(
            || fixed.iter().position(|&p| p == opts.preset).unwrap_or(0),
            |i| fixed.len() + i,
        );
        for _ in 0..count {
            index = (index + if forward { 1 } else { count - 1 }) % count;
            if let Some(&preset) = fixed.get(index) {
                opts.preset = preset;
                opts.landscape = None;
                sounds.push(UiSound::Tab);
                return;
            }
            if self.landscapes[index - fixed.len()].available {
                self.pick_landscape(index - fixed.len(), opts, sounds);
                return;
            }
        }
    }

    fn landscape_row(&self, opts: &WorldOptionsSelection) -> bool {
        self.has_landscapes(opts)
            && !matches!(
                opts.preset,
                WorldPresetChoice::Flat | WorldPresetChoice::SingleBiome
            )
    }

    fn page_buttons(&self, size: (f32, f32)) -> Option<(Rect, Rect)> {
        let row = self.preset_rect(size);
        let y = row.bottom() + 8.0;
        (self.landscapes.len() > PAGE_SIZE).then(|| {
            (
                Rect::new(row.x, y, 28.0, row.h),
                Rect::new(row.right() - 28.0, y, 28.0, row.h),
            )
        })
    }

    fn choice_rects(&self, size: (f32, f32)) -> impl Iterator<Item = (usize, Rect)> {
        let row = self.preset_rect(size);
        let pad = if self.page_buttons(size).is_some() {
            34.0
        } else {
            0.0
        };
        let start = self.landscape_page * PAGE_SIZE;
        let end = (start + PAGE_SIZE).min(self.landscapes.len());
        let width = (row.w - 2.0 * pad + 6.0) / (end - start).max(1) as f32;
        (start..end).map(move |i| {
            let x = row.x + pad + width * (i - start) as f32;
            (i, Rect::new(x, row.bottom() + 8.0, width - 6.0, row.h))
        })
    }

    pub(super) fn landscape_click(
        &mut self,
        size: (f32, f32),
        (x, y): (f32, f32),
        opts: &mut WorldOptionsSelection,
        sounds: &mut Vec<UiSound>,
    ) -> bool {
        if !self.landscape_row(opts) {
            return false;
        }
        if let Some((prev, next)) = self.page_buttons(size) {
            if prev.contains(x, y) || next.contains(x, y) {
                let pages = self.landscapes.len().div_ceil(PAGE_SIZE);
                let direction = if next.contains(x, y) { 1 } else { pages - 1 };
                self.landscape_page = (self.landscape_page + direction) % pages;
                sounds.push(UiSound::Tab);
                return true;
            }
        }
        let clicked = self
            .choice_rects(size)
            .find(|(_, rect)| rect.contains(x, y));
        if let Some((index, _)) = clicked {
            self.pick_landscape(index, opts, sounds);
            return true;
        }
        false
    }
}
