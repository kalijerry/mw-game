//! 创造物品栏：外置带图标分类标签栏、模糊搜索框、统一滚动条、警示垃圾格与手柄网格导航。
//! “背包”标签切换为随身背包页（不显示生存饮食面板），标签条位置两边保持一致。

mod draw;
mod events;
mod ops;

use mw_items::{Category, ItemId, ItemRegistry, PlayerInv};

use crate::action::UiAction;
use crate::draw::Rect;
use crate::inventory_screen::InventoryScreen;
use crate::keybinds::gamepad::{GridFocus, NavDir};
use crate::pack_ui::UiScope;
use crate::theme::*;
use crate::ui_audio::UiSound;
use crate::widgets::{fuzzy_match, grid_rects, grid_width, nav_grid};
use crate::Data;

pub(super) const COLS: usize = 9;
pub(super) const ROWS: usize = 4;
pub(super) const TAB_H: f32 = 26.0;
pub(super) const STEP: f32 = SLOT_SIZE + SLOT_GAP;

/// 创造物品栏状态与交互控制器。
pub struct CreativeScreen {
    /// 当前选中的分类页签下标（末项为「背包」）。
    pub tab: usize,
    /// 搜索关键字。
    pub query: String,
    /// 搜索框是否在输入：点一下搜索框才进入，点别处退出。
    pub focused: bool,
    pub(crate) scroll: usize,
    /// 正在拖动滚动条。
    pub(crate) dragging: bool,
    pub(crate) results: Vec<ItemId>,
    pub(super) tabs: Vec<(String, Option<Category>)>,
    pub(crate) inner: InventoryScreen,
    pub(crate) size: (f32, f32),
    pub(crate) pointer: (f32, f32),
    /// 手柄/键盘在当前结果网格中的焦点状态。
    pub(super) grid_focus: Option<GridFocus>,
    /// 自上次取走以来的物品栏操作，见 `crate::slot_ops`。
    pub ops: Vec<crate::slot_ops::SlotOp>,
    pub(super) sounds: Vec<UiSound>,
}

impl CreativeScreen {
    /// 窗口外框，查询栏据此避开它。
    pub(crate) fn panel_rect(&self) -> Rect {
        let base = if self.tab == self.bag() {
            self.inner.panel_rect()
        } else {
            self.rect()
        };
        let top = (base.y - TAB_H - 2.0).max(0.0);
        Rect::new(base.x, top, base.w, base.bottom() - top)
    }

    /// 使用基础分类标签创建创造物品栏。
    pub fn new(size: (f32, f32), reg: &ItemRegistry) -> Self {
        Self::with_tabs(size, reg, &UiScope::base_tabs())
    }

    /// 用宿主登记的分类标签创建创造物品栏；末项固定视为“背包”标签。
    pub fn with_tabs(
        size: (f32, f32),
        reg: &ItemRegistry,
        tabs: &[(String, Option<Category>)],
    ) -> Self {
        let tabs = if tabs.is_empty() {
            UiScope::base_tabs()
        } else {
            tabs.to_vec()
        };
        let mut inner = InventoryScreen::new(size, 2);
        inner.set_show_diet(false);
        inner.panel.clone_on_middle = true;
        let mut s = Self {
            tab: 0,
            query: String::new(),
            focused: false,
            scroll: 0,
            dragging: false,
            results: Vec::new(),
            tabs,
            inner,
            size,
            pointer: (0.0, 0.0),
            grid_focus: None,
            ops: Vec::new(),
            sounds: Vec::new(),
        };
        s.requery(reg);
        s
    }

    /// 取出并清空创造界面产生的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    /// 当前可见标签名称，末项为“背包”。
    pub fn tab_names(&self) -> Vec<&str> {
        self.tabs.iter().map(|(n, _)| n.as_str()).collect()
    }

    pub(super) fn bag(&self) -> usize {
        self.tabs.len().saturating_sub(1)
    }

    pub(super) fn requery(&mut self, reg: &ItemRegistry) {
        let cat = self.tabs[self.tab.min(self.bag())].1;
        let exact: Vec<ItemId> = mw_items::lookup::search_with_names(reg, &self.query, |id| {
            crate::i18n::item_def_name(reg.get(id))
        })
        .into_iter()
        .filter(|&i| cat.is_none_or(|c| reg.get(i).category == c))
        .collect();
        self.results = if !exact.is_empty() || self.query.trim().is_empty() {
            exact
        } else {
            reg.ids()
                .filter(|&i| {
                    let def = reg.get(i);
                    cat.is_none_or(|c| def.category == c)
                        && (fuzzy_match(&crate::i18n::item_def_name(def), &self.query)
                            || fuzzy_match(&def.key, &self.query)
                            || def.aliases.iter().any(|a| fuzzy_match(a, &self.query)))
                })
                .collect()
        };
        self.scroll = 0;
        self.dragging = false;
        self.grid_focus = None;
    }

    /// 创造页面板主体位置（上方为外置分类标签栏留出空间）。
    pub(crate) fn rect(&self) -> Rect {
        let min_tab_w = self.tabs.len() as f32 * 56.0;
        let w = (grid_width(COLS) + 2.0 * PAD + 8.0 + SLOT_SIZE).max(min_tab_w);
        let h = 58.0 + ROWS as f32 * STEP + 10.0 + SLOT_SIZE + PAD + 4.0;
        let top_min = TAB_H + 4.0;
        Rect::new(
            ((self.size.0 - w) / 2.0).floor().max(0.0),
            ((self.size.1 - h) / 2.0).floor().max(top_min),
            w,
            h,
        )
    }

    /// 外置顶部独立分类标签栏，不挤占面板标题行。
    pub(crate) fn tab_rects(&self, panel: Rect) -> Vec<Rect> {
        let n = self.tabs.len().max(1);
        let gap = 4.0;
        let avail = panel.w.max(n as f32 * 44.0);
        let w = ((avail - gap * (n - 1) as f32) / n as f32)
            .floor()
            .max(40.0);
        let y = (panel.y - TAB_H - 1.0).max(2.0);
        (0..self.tabs.len())
            .map(|i| Rect::new(panel.x + i as f32 * (w + gap), y, w, TAB_H))
            .collect()
    }

    pub(super) fn panel_of(&self, data: &Data, player: &PlayerInv) -> Rect {
        if self.tab == self.bag() {
            self.inner.current_layout(data.items, player).window
        } else {
            self.rect()
        }
    }

    pub(crate) fn cells(&self, r: Rect) -> Vec<(Rect, ItemId)> {
        let x = r.x + PAD;
        grid_rects(x, r.y + 58.0, COLS, ROWS)
            .into_iter()
            .zip(self.results.iter().skip(self.scroll * COLS).copied())
            .collect()
    }

    pub(crate) fn hotbar(&self, r: Rect) -> Vec<Rect> {
        let x = r.x + PAD;
        grid_rects(x, r.y + 58.0 + ROWS as f32 * STEP + 10.0, COLS, 1)
    }

    pub(crate) fn trash(&self, r: Rect) -> Rect {
        let y = r.y + 58.0 + ROWS as f32 * STEP + 10.0;
        Rect::new(r.right() - PAD - SLOT_SIZE, y, SLOT_SIZE, SLOT_SIZE)
    }

    pub(super) fn set_scroll(&mut self, next: usize) {
        if next != self.scroll {
            self.scroll = next;
            self.sounds.push(UiSound::Tick);
        }
    }

    pub(super) fn step_grid_focus(&mut self, dir: NavDir) {
        if self.results.is_empty() {
            return;
        }
        let mut gf = self
            .grid_focus
            .unwrap_or_else(|| GridFocus::new(COLS, self.results.len(), false));
        let prev = gf.index;
        let next = nav_grid(&mut gf, COLS, self.results.len(), false, dir);
        self.grid_focus = Some(gf);
        let row = next / COLS;
        if row < self.scroll {
            self.scroll = row;
        } else if row >= self.scroll + ROWS {
            self.scroll = row + 1 - ROWS;
        }
        if next != prev {
            self.sounds.push(UiSound::Tick);
        }
    }

    /// 搜索框开着：字母键作为文字输入，不触发其他快捷键。
    pub fn typing(&self) -> bool {
        self.tab != self.bag() && self.focused
    }

    pub(crate) fn item_at(&self, panel: Rect) -> Option<ItemId> {
        let (x, y) = self.pointer;
        self.cells(panel)
            .into_iter()
            .find(|(r, _)| r.contains(x, y))
            .map(|c| c.1)
    }

    pub(super) fn switch(
        &mut self,
        tab: usize,
        data: &Data,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();
        let bag = self.bag();
        if self.tab == bag && tab != bag {
            actions = self.inner.close(data.items, player);
        }
        if self.tab != tab {
            self.tab = tab;
            self.requery(data.items);
            self.sounds.push(UiSound::Tab);
        }
        actions
    }

    /// 关闭时丢掉光标上的物品并同步垃圾格操作；“背包”标签里的合成格内容还给背包。
    pub fn close(&mut self, data: &Data, player: &mut PlayerInv) -> Vec<UiAction> {
        if self.tab == self.bag() {
            return self.inner.close(data.items, player);
        }
        if player.cursor.0.take().is_some() {
            crate::slot_ops::record_palette(&mut self.ops, 0, crate::slot_ops::PALETTE_TRASH);
        }
        Vec::new()
    }
}

#[cfg(test)]
mod pinyin_tests {
    use super::*;

    #[test]
    fn creative_search_supports_pinyin_and_ranks_key_first() {
        let reg = ItemRegistry::from_json(
            r#"{"items":[
                {"key":"workbench","name":"工作台","category":"block"},
                {"key":"gzt_chip","name":"控制片","category":"material"}
            ]}"#,
        )
        .unwrap();
        let mut s = CreativeScreen::new((1280.0, 720.0), &reg);
        s.query = "gongzuotai".into();
        s.requery(&reg);
        let keys: Vec<_> = s.results.iter().map(|&i| reg.get(i).key.as_str()).collect();
        assert_eq!(keys, vec!["workbench"]);

        s.query = "gzt".into();
        s.requery(&reg);
        let keys: Vec<_> = s.results.iter().map(|&i| reg.get(i).key.as_str()).collect();
        assert_eq!(keys, vec!["gzt_chip", "workbench"]);
    }
}
