//! 供料终端：按装配台和机器分组，支持按机器名/产物名快速过滤，查看、放入和取下工艺卡。
//!
//! 界面不认识库网。点有卡的格交出 [`UiAction::PatternTake`]，点空格交出
//! [`UiAction::PatternPut`]（放哪张由外壳按手持物品决定），之后用
//! [`ProviderScreen::set_groups`] 换上新状态。过滤不改变动作回报的真实组下标。

mod draw;
mod home;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use mw_items::{ItemId, ItemRegistry};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 一张卡：各项是（物品编号，数量）或（流体登记键，毫升），产物第一项是主产物。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardRow {
    pub inputs: Vec<(u32, u64)>,
    pub outputs: Vec<(u32, u64)>,
    pub fluid_inputs: Vec<(String, u64)>,
    pub fluid_outputs: Vec<(String, u64)>,
}

/// 一组：一台装配台或一个供料口。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CardGroup {
    pub name: String,
    pub slots: Vec<Option<CardRow>>,
}

const COLS: usize = 8;
const VISIBLE: usize = 4;
const CELL: f32 = SLOT_SIZE;
const PITCH: f32 = CELL + 2.0;
const SEARCH_H: f32 = 22.0;
const TOP_Y: f32 = 58.0;
const HEAD: f32 = 20.0;
const GROUP_H: f32 = HEAD + PITCH + 6.0;
const BAR_W: f32 = 10.0;

pub struct ProviderScreen {
    groups: Vec<CardGroup>,
    /// 当前过滤命中的真实组下标。
    filtered: Vec<usize>,
    /// 缓存已见产物物品编号到小写显示名的映射，确保 `set_groups` 刷新时不丢失按产物名过滤结果。
    output_names: HashMap<u32, String>,
    search: String,
    search_focused: bool,
    first: usize,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
    /// 单台窗口才有：现状行和背包。
    home: Option<Box<home::Home>>,
}

impl ProviderScreen {
    pub fn new(size: (f32, f32), groups: Vec<CardGroup>) -> Self {
        let w = 2.0 * PAD + COLS as f32 * PITCH - 2.0 + 6.0 + BAR_W;
        let h = TOP_Y + VISIBLE as f32 * GROUP_H + PAD;
        let rect = Rect::new(
            ((size.0 - w) / 2.0).floor().max(0.0),
            ((size.1 - h) / 2.0).floor().max(0.0),
            w,
            h,
        );
        let filtered = (0..groups.len()).collect();
        Self {
            groups,
            filtered,
            output_names: HashMap::new(),
            search: String::new(),
            search_focused: false,
            first: 0,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
            home: None,
        }
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 搜索过滤框是否拥有输入焦点。
    pub fn is_search_focused(&self) -> bool {
        self.search_focused
    }

    /// 当前搜索词。
    pub fn search(&self) -> &str {
        &self.search
    }

    /// 顶部快速过滤框矩形。
    pub fn search_rect(&self) -> Rect {
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + 30.0,
            self.rect.w - 2.0 * PAD,
            SEARCH_H,
        )
    }

    pub(crate) fn panel_rect(&self) -> Rect {
        self.rect
    }

    pub fn groups(&self) -> &[CardGroup] {
        &self.groups
    }

    /// 返回当前过滤结果对应的真实组下标切片。
    pub fn visible_group_indices(&self) -> &[usize] {
        &self.filtered
    }

    pub fn set_groups(&mut self, groups: Vec<CardGroup>) {
        self.groups = groups;
        self.rebuild_filter(None);
    }

    /// 按指定查询词过滤分组（匹配机器名与产物名）。
    pub fn set_filter(&mut self, query: &str, items: &ItemRegistry) {
        self.search = query.to_owned();
        self.first = 0;
        self.cache_item_names(items);
        self.rebuild_filter(Some(items));
    }

    fn cache_item_names(&mut self, items: &ItemRegistry) {
        for g in &self.groups {
            for card in g.slots.iter().flatten() {
                for &(id, _) in &card.outputs {
                    if (id as usize) < items.len() {
                        let name = crate::i18n::item_def_name(items.get(ItemId(id))).to_lowercase();
                        self.output_names.insert(id, name);
                    }
                }
            }
        }
    }

    fn rebuild_filter(&mut self, items: Option<&ItemRegistry>) {
        if let Some(reg) = items {
            self.cache_item_names(reg);
        }
        if self.search.trim().is_empty() {
            self.filtered = (0..self.groups.len()).collect();
        } else {
            self.filtered = self
                .groups
                .iter()
                .enumerate()
                .filter(|(_, g)| {
                    if mw_items::pinyin::name_matches(&g.name, &self.search) {
                        return true;
                    }
                    g.slots.iter().flatten().any(|card| {
                        card.outputs.iter().any(|&(id, _)| {
                            self.output_names.get(&id).is_some_and(|name| {
                                mw_items::pinyin::name_matches(name, &self.search)
                            })
                        })
                    })
                })
                .map(|(i, _)| i)
                .collect();
        }
        self.first = self.first.min(self.max_first());
    }

    fn max_first(&self) -> usize {
        self.filtered.len().saturating_sub(VISIBLE)
    }

    /// 分组区域离窗口顶边的距离。
    fn top(&self) -> f32 {
        let home = self.home.as_ref();
        home.map_or(TOP_Y, |h| 30.0 + h.lines.len() as f32 * home::LINE)
    }

    fn group_rect(&self, row: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD - 2.0,
            self.rect.y + self.top() + row as f32 * GROUP_H,
            COLS as f32 * PITCH + 2.0,
            GROUP_H - 3.0,
        )
    }

    /// 可见第 `row` 组的第 `slot` 格。
    pub fn slot_rect(&self, row: usize, slot: usize) -> Rect {
        Rect::new(
            self.rect.x + PAD + slot as f32 * PITCH,
            self.rect.y + self.top() + row as f32 * GROUP_H + HEAD,
            CELL,
            CELL,
        )
    }

    /// 指针下的（真实组下标，格下标）。
    fn hit(&self) -> Option<(usize, usize)> {
        let (x, y) = self.pointer;
        let visible = VISIBLE.min(self.filtered.len().saturating_sub(self.first));
        (0..visible).find_map(|row| {
            let group_idx = self.filtered[self.first + row];
            let slots = self.groups[group_idx].slots.len().min(COLS);
            (0..slots)
                .find(|&s| self.slot_rect(row, s).contains(x, y))
                .map(|s| (group_idx, s))
        })
    }

    /// 处理输入事件（无物品表时仅按机器名过滤）。
    pub fn event(&mut self, ev: &UiEvent) -> Vec<UiAction> {
        self.handle_event(ev, None)
    }

    /// 处理输入事件，支持同时按机器名与产物名过滤。
    pub(crate) fn event_with_items(&mut self, ev: &UiEvent, items: &ItemRegistry) -> Vec<UiAction> {
        self.handle_event(ev, Some(items))
    }

    fn handle_event(&mut self, ev: &UiEvent, items: Option<&ItemRegistry>) -> Vec<UiAction> {
        match *ev {
            UiEvent::Key(Key::Escape) if self.search_focused => {
                self.search_focused = false;
                self.sounds.push(UiSound::Back);
            }
            UiEvent::Key(Key::Escape) => {
                self.sounds.push(UiSound::Back);
                return vec![UiAction::Closed];
            }
            UiEvent::Move { x, y } => self.pointer = (x, y),
            UiEvent::Scroll(d) => {
                let max = self.max_first() as i64;
                self.first = (self.first as i64 + i64::from(d)).clamp(0, max) as usize;
            }
            UiEvent::Press { button, .. } if button != Button::Middle => {
                let hit_search = self.home.is_none()
                    && button == Button::Left
                    && self.search_rect().contains(self.pointer.0, self.pointer.1);
                if hit_search {
                    if !self.search_focused {
                        self.sounds.push(UiSound::Click);
                    }
                    self.search_focused = true;
                    return vec![];
                }
                self.search_focused = false;
                if let Some((group, slot)) = self.hit() {
                    let filled = self.groups[group].slots[slot].is_some();
                    self.sounds.push(UiSound::Click);
                    return vec![if filled {
                        UiAction::PatternTake { group, slot }
                    } else {
                        UiAction::PatternPut { group, slot }
                    }];
                }
            }
            UiEvent::Key(Key::Backspace) if self.search_focused && self.search.pop().is_some() => {
                self.first = 0;
                self.rebuild_filter(items);
            }
            UiEvent::Char(c)
                if self.search_focused && !c.is_control() && self.search.chars().count() < 24 =>
            {
                self.search.push(c);
                self.first = 0;
                self.rebuild_filter(items);
            }
            _ => {}
        }
        vec![]
    }
}
