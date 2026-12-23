//! 常驻物品列表：背包、创造栏、机器窗口、库网窗口打开时铺在屏幕右侧，
//! 带高级检索语法、可合成实时筛选、排序、变体折叠组与搜索历史。

pub(crate) mod cache;
mod draw;
mod events;
pub(crate) mod toolbar;

use std::rc::Rc;

use cache::Cache;
use mw_items::search::{CatalogSlot, CatalogSort, CraftableFilter};
use mw_items::{Inventory, ItemId, ItemRegistry, RecipeRegistry, StationBook};
use toolbar::{ToolbarState, HISTORY_BTN_W, TOOLBAR_H};

use crate::draw::Rect;
use crate::recipe_window::{RecipeWindow, Target};
use crate::ui_audio::UiSound;

/// 物品格边长，格子之间不留缝。
pub(crate) const CELL: f32 = 32.0;
/// 查询栏的常规宽度：七列物品加两侧边距。
pub const DOCK_WIDTH: f32 = crate::layout_3col::DOCK_DEFAULT;
/// 窄到三列还放不下就不显示。
pub const DOCK_MIN: f32 = crate::layout_3col::DOCK_MIN;
/// 翻页行与搜索行的高度。
pub(crate) const BAR: f32 = 24.0;

/// 查询栏访问物品、配方与背包的只读视图。
#[derive(Clone, Copy)]
pub struct DockView<'a> {
    pub items: &'a ItemRegistry,
    pub recipes: &'a RecipeRegistry,
    pub inv: &'a Inventory,
}

/// 打开配方窗口时看哪一类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockMode {
    HowToMake,
    UsedFor,
    /// 全部流体配方。
    Fluids,
}

/// 查询栏的状态。
#[derive(Debug, Default)]
pub struct LookupDock {
    pub(crate) query: String,
    pub(crate) focus: bool,
    pub(crate) page: usize,
    /// 只列收藏的物品。
    pub(crate) only_marks: bool,
    pub(crate) pointer: (f32, f32),
    pub(crate) cache: Cache,
    pub(crate) toolbar: ToolbarState,
    /// 窄屏/触控下右侧目录抽屉是否展开（与左收藏栏抽屉互斥）。
    pub(crate) drawer_open: bool,
    /// 机器等级与流体配方，宿主装入前为空。
    pub(crate) book: Rc<StationBook>,
    pub window: RecipeWindow,
    sounds: Vec<UiSound>,
}

/// 查询栏的摆法。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub rect: Rect,
    /// 当前窗口为它让位要横移的距离（不大于 0）。
    pub shift: f32,
    /// 书签开关：屏幕左下角，被窗口挡住时放到搜索框左边。
    pub mark: Rect,
}

/// 由三栏协调器算出的右栏矩形与主屏位移构造 [`Placement`]，书签筛选按钮固定在搜索框左侧。
pub(crate) fn placement_from(rect: Rect, shift: f32) -> Placement {
    let mark = Rect::new(rect.x, rect.bottom() - BAR, BAR, BAR);
    Placement { rect, shift, mark }
}

/// `panel` 是当前窗口居中时的外框。经 [`crate::layout_3col::place_dock_only`] 计算右栏位置与让位，
/// 移除旧左下角孤立按钮冗余，统一把书签筛选键放在右栏搜索框左侧。
pub fn place(size: (f32, f32), panel: Rect) -> Option<Placement> {
    let (rect, shift) = crate::layout_3col::place_dock_only(size, panel)?;
    Some(placement_from(rect, shift))
}

impl LookupDock {
    /// 取出并清空查询栏与内部配方窗口产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        let mut out = std::mem::take(&mut self.sounds);
        out.extend(self.window.take_sounds());
        out
    }

    pub(crate) fn push_sound(&mut self, sound: UiSound) {
        self.sounds.push(sound);
    }

    /// 当前搜索词命中的物品（简化兼容入口）。
    pub fn results(&mut self, reg: &ItemRegistry) -> Rc<[ItemId]> {
        self.cache.order(reg, &self.query, &[])
    }

    /// 当前查询字符串。
    pub fn query(&self) -> &str {
        &self.query
    }

    /// 当前实时可合成筛选模式。
    pub fn craftable_filter(&self) -> CraftableFilter {
        self.toolbar.filter
    }

    /// 设置实时可合成筛选模式并回到第 1 页。
    pub fn set_craftable_filter(&mut self, filter: CraftableFilter) {
        self.toolbar.filter = filter;
        self.page = 0;
    }

    /// 当前排序模式。
    pub fn catalog_sort(&self) -> CatalogSort {
        self.toolbar.sort
    }

    /// 设置排序模式并回到第 1 页。
    pub fn set_catalog_sort(&mut self, sort: CatalogSort) {
        self.toolbar.sort = sort;
        self.page = 0;
    }

    /// 切换指定变体折叠组的展开状态。
    pub fn toggle_group(&mut self, group_key: &str) -> bool {
        self.toolbar.toggle_group(group_key)
    }

    /// 判断变体组当前是否已展开。
    pub fn is_group_expanded(&self, group_key: &str) -> bool {
        self.toolbar.expanded_groups.contains(group_key)
    }

    /// 搜索历史下拉列表当前是否展开。
    pub fn history_open(&self) -> bool {
        self.toolbar.history_open
    }

    /// 可合成缓存已重算的次数（用于测试核验未变化时复用缓存）。
    pub fn craft_recomputes(&self) -> u64 {
        self.cache.craft_recomputes()
    }

    pub(crate) fn requery(&mut self, edit: impl FnOnce(&mut String)) {
        edit(&mut self.query);
        self.toolbar.reset_cursor();
        self.page = 0;
    }

    /// 打开配方窗口看某个物品。
    pub fn show(&mut self, item: ItemId, mode: DockMode) {
        self.window.open(match mode {
            DockMode::Fluids => Target::AllFluids,
            mode => Target::Item {
                item,
                uses: mode == DockMode::UsedFor,
            },
        });
    }

    /// 对某个物品按查询键：第一次看怎么做，同一物品再按一次看能用来做什么。
    pub(crate) fn look_up(&mut self, item: ItemId) {
        let making = Target::Item { item, uses: false };
        let uses = self.window.target() == Some(&making);
        self.window.open(Target::Item { item, uses });
    }

    /// 当前筛选、排序与变体折叠后的全部目录格子。
    pub fn slots(&self, view: DockView<'_>, marks: &[String]) -> Rc<[CatalogSlot]> {
        self.cache.catalog_slots(
            view.items,
            view.recipes,
            view.inv,
            &self.book,
            &self.query,
            marks,
            self.only_marks,
            self.toolbar.filter,
            self.toolbar.sort,
            &self.toolbar.expanded_groups,
        )
    }

    pub(crate) fn cols(rect: Rect) -> usize {
        ((rect.w / CELL).floor() as usize).max(1)
    }

    pub(crate) fn rows(rect: Rect) -> usize {
        let reserved = 2.0 * BAR + TOOLBAR_H + 14.0;
        (((rect.h - reserved) / CELL).floor() as usize).max(1)
    }

    pub fn pages(&self, rect: Rect, view: DockView<'_>, marks: &[String]) -> usize {
        let per = Self::cols(rect) * Self::rows(rect);
        self.slots(view, marks).len().div_ceil(per).max(1)
    }

    pub(crate) fn turn(&mut self, step: i32, pages: usize) {
        let at = self.page.min(pages.saturating_sub(1)) as i32;
        self.page = (at + step).rem_euclid(pages.max(1) as i32) as usize;
    }

    /// 本页物品与折叠组格子。
    pub fn cells(
        &self,
        rect: Rect,
        view: DockView<'_>,
        marks: &[String],
    ) -> Vec<(Rect, CatalogSlot)> {
        let (cols, rows) = (Self::cols(rect), Self::rows(rect));
        let list = self.slots(view, marks);
        let per = cols * rows;
        let page = self.page.min(list.len().saturating_sub(1) / per);
        let x = rect.right() - cols as f32 * CELL;
        list.iter()
            .skip(page * per)
            .take(per)
            .enumerate()
            .map(|(i, slot)| {
                let at = Rect::new(
                    x + (i % cols) as f32 * CELL,
                    rect.y + BAR + 6.0 + (i / cols) as f32 * CELL,
                    CELL,
                    CELL,
                );
                (at, slot.clone())
            })
            .collect()
    }

    pub(crate) fn arrows(rect: Rect) -> (Rect, Rect) {
        (
            Rect::new(rect.x, rect.y, BAR, BAR),
            Rect::new(rect.right() - BAR, rect.y, BAR, BAR),
        )
    }

    pub(crate) fn fluids_button(rect: Rect) -> Rect {
        Rect::new(rect.right() - BAR, rect.bottom() - BAR, BAR, BAR)
    }

    pub(crate) fn search_box(rect: Rect, mark: Rect) -> Rect {
        let left = if mark.x >= rect.x { BAR + 4.0 } else { 0.0 };
        Rect::new(
            rect.x + left,
            rect.bottom() - BAR,
            (rect.w - left - BAR - HISTORY_BTN_W - 6.0).max(20.0),
            BAR,
        )
    }

    /// 筛选按钮与排序按钮矩形（供测试与无障碍定位）。
    pub fn toolbar_rects(rect: Rect) -> (Rect, Rect) {
        toolbar::toolbar_rects(rect)
    }

    /// 搜索历史下拉按钮矩形。
    pub fn history_button(rect: Rect) -> Rect {
        toolbar::history_button(rect)
    }

    /// 窄屏下右侧目录抽屉是否已展开。
    pub fn drawer_open(&self) -> bool {
        self.drawer_open
    }

    /// 设置窄屏下右侧目录抽屉的展开状态。
    pub fn set_drawer_open(&mut self, open: bool) {
        self.drawer_open = open;
    }

    /// 变体折叠组角标点击区。
    pub fn group_badge_rect(cell: Rect) -> Rect {
        toolbar::group_badge_rect(cell)
    }
}
