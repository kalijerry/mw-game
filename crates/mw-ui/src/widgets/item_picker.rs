//! 统一模糊搜索物品选择器控件：状态管理、模糊匹配与键盘/手柄导航。
//!
//! 供创造、配方、分拣筛管与物流请求器复用；绘制实现见子模块 `draw`。

mod draw;
pub use draw::{draw_item_picker, item_at, max_scroll};

use mw_items::ItemId;

use crate::draw::Color;
use crate::input::Key;
use crate::keybinds::gamepad::{GridFocus, NavDir, PadButton};
use crate::ui_audio::UiSound;

/// 物品选择器展示条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PickerItem {
    /// 物品标识。
    pub id: ItemId,
    /// 内部键名（支持模糊搜索）。
    pub key: String,
    /// 展示名（支持模糊搜索）。
    pub name: String,
    /// 所属分类标签。
    pub category: String,
    /// 持有或显示数量（大于 1 时绘制角标）。
    pub count: u32,
    /// 无贴图回退色块颜色。
    pub color: Color,
}

/// 物品选择器交互状态。
#[derive(Clone, Debug)]
pub struct ItemPickerState {
    /// 搜索输入文本。
    pub query: String,
    /// 分类页签列表（索引 `0` 通常为 `"全部"`，空列表表示不限分类）。
    pub categories: Vec<String>,
    /// 当前选中分类下标。
    pub active_category: usize,
    /// 搜索框是否聚焦。
    pub search_focused: bool,
    /// 网格焦点状态。
    pub focus: GridFocus,
    /// 滚动偏移（逻辑 px）。
    pub scroll: f32,
    /// 当前悬停网格下标（过滤后列表内）。
    pub hover: Option<usize>,
}

impl Default for ItemPickerState {
    fn default() -> Self {
        Self {
            query: String::new(),
            categories: Vec::new(),
            active_category: 0,
            search_focused: false,
            focus: GridFocus::new(1, 0, false),
            scroll: 0.0,
            hover: None,
        }
    }
}

/// 大小写不敏感的子串或有序子序列模糊匹配。
pub fn fuzzy_match(haystack: &str, needle: &str) -> bool {
    let needle = needle.trim();
    if needle.is_empty() {
        return true;
    }
    let h = haystack.to_lowercase();
    let n = needle.to_lowercase();
    if h.contains(&n) {
        return true;
    }
    let mut chars = h.chars();
    for nc in n.chars() {
        if !chars.any(|hc| hc == nc) {
            return false;
        }
    }
    true
}

impl ItemPickerState {
    /// 按当前分类与搜索词过滤条目，返回匹配的原切片下标。
    pub fn filtered_indices(&self, items: &[PickerItem]) -> Vec<usize> {
        let cat = self
            .categories
            .get(self.active_category)
            .filter(|_| self.active_category > 0)
            .map(String::as_str);
        items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                let cat_ok = cat.is_none_or(|c| item.category == c);
                cat_ok
                    && (fuzzy_match(&item.name, &self.query) || fuzzy_match(&item.key, &self.query))
            })
            .map(|(idx, _)| idx)
            .collect()
    }

    /// 切换分类页签并重置滚动与焦点，返回 [`UiSound::Tab`]。
    pub fn set_category(&mut self, index: usize) -> Option<UiSound> {
        if self.categories.is_empty() {
            return None;
        }
        let next = index.min(self.categories.len() - 1);
        if next == self.active_category {
            return None;
        }
        self.active_category = next;
        self.scroll = 0.0;
        self.focus.index = 0;
        Some(UiSound::Tab)
    }

    /// 处理键盘导航、分类切换与确认动作。
    pub fn handle_key(
        &mut self,
        key: Key,
        items: &[PickerItem],
        cols: usize,
    ) -> (Option<ItemId>, Option<UiSound>) {
        let filtered = self.filtered_indices(items);
        self.focus.cols = cols.max(1);
        self.focus.len = filtered.len();
        match key {
            Key::Left => (None, self.move_focus(NavDir::Left)),
            Key::Right => (None, self.move_focus(NavDir::Right)),
            Key::Up => (None, self.move_focus(NavDir::Up)),
            Key::Down => (None, self.move_focus(NavDir::Down)),
            Key::Tab | Key::NextPage if !self.categories.is_empty() => {
                let next = (self.active_category + 1) % self.categories.len();
                (None, self.set_category(next))
            }
            Key::PrevPage if !self.categories.is_empty() => {
                let prev = if self.active_category == 0 {
                    self.categories.len() - 1
                } else {
                    self.active_category - 1
                };
                (None, self.set_category(prev))
            }
            Key::Enter => {
                let picked = filtered.get(self.focus.index).map(|&i| items[i].id);
                let sound = picked.map_or(UiSound::Denied, |_| UiSound::Click);
                (picked, Some(sound))
            }
            Key::Escape => (None, Some(UiSound::Back)),
            _ => (None, None),
        }
    }

    /// 处理手柄方向键、肩键切分类与确认/返回键。
    pub fn handle_pad(
        &mut self,
        btn: PadButton,
        items: &[PickerItem],
        cols: usize,
    ) -> (Option<ItemId>, Option<UiSound>) {
        match btn {
            PadButton::DpadLeft => self.handle_key(Key::Left, items, cols),
            PadButton::DpadRight => self.handle_key(Key::Right, items, cols),
            PadButton::DpadUp => self.handle_key(Key::Up, items, cols),
            PadButton::DpadDown => self.handle_key(Key::Down, items, cols),
            PadButton::RightBumper => self.handle_key(Key::NextPage, items, cols),
            PadButton::LeftBumper => self.handle_key(Key::PrevPage, items, cols),
            PadButton::South => self.handle_key(Key::Enter, items, cols),
            PadButton::East => self.handle_key(Key::Escape, items, cols),
            _ => (None, None),
        }
    }

    fn move_focus(&mut self, dir: NavDir) -> Option<UiSound> {
        let prev = self.focus.index;
        let next = self.focus.move_dir(dir);
        (next != prev).then_some(UiSound::Tick)
    }
}
