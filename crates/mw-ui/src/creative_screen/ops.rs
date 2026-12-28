//! 创造物品栏的格子操作、滚动几何与对外坐标查询辅助。

use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};

use super::{CreativeScreen, COLS, ROWS};
use crate::draw::Rect;
use crate::input::Button;
use crate::slot_ops::{
    record, record_palette, KIND_CLICK, PALETTE_FILL, PALETTE_GIVE, PALETTE_LEFT, PALETTE_RIGHT,
    PALETTE_TRASH,
};
use crate::slots::clone_full;
use crate::slots::{Region, Target};
use crate::theme::*;
use crate::widgets::scrollbar_thumb_rect;

pub(super) fn full(reg: &ItemRegistry, item: ItemId) -> ItemStack {
    ItemStack::new(item, reg.max_stack(item))
}

/// 快捷栏格的点击：光标空就拿起，光标有东西同类合并、否则互换；右键放一件或取一半。
pub(super) fn click_hotbar(reg: &ItemRegistry, p: &mut PlayerInv, i: usize, b: Button) {
    debug_assert!(i < HOTBAR);
    let (slot, cur) = (p.inv.get(i), p.cursor.0);
    match (slot, cur, b) {
        (Some(s), None, Button::Right) => {
            let take = s.count.div_ceil(2);
            p.cursor.0 = Some(s.with_count(take));
            p.inv
                .set(i, (s.count > take).then(|| s.with_count(s.count - take)));
        }
        (None, Some(c), Button::Right) => {
            p.inv.set(i, Some(c.with_count(1)));
            p.cursor.0 = (c.count > 1).then(|| c.with_count(c.count - 1));
        }
        (Some(s), Some(c), _) if s.same_kind(&c) => {
            let room = reg.max_stack(s.item).saturating_sub(s.count).min(c.count);
            p.inv.set(i, Some(s.with_count(s.count + room)));
            p.cursor.0 = (c.count > room).then(|| c.with_count(c.count - room));
        }
        _ => {
            p.inv.set(i, cur);
            p.cursor.0 = slot;
        }
    }
}

impl CreativeScreen {
    /// 还能往下滚多少行。
    pub(crate) fn max_scroll(&self) -> usize {
        self.results.len().div_ceil(COLS).saturating_sub(ROWS)
    }

    /// 滚动条的槽，在垃圾格上方同一列。
    pub(crate) fn bar(&self, r: Rect) -> Rect {
        let x = r.right() - PAD - SLOT_SIZE + (SLOT_SIZE - 12.0) / 2.0;
        Rect::new(
            x,
            r.y + 58.0,
            12.0,
            ROWS as f32 * (SLOT_SIZE + SLOT_GAP) - SLOT_GAP,
        )
    }

    /// 鼠标在竖直位置 `y` 时对应的滚动行数。
    pub(crate) fn scroll_at(&self, r: Rect, y: f32) -> usize {
        let bar = self.bar(r);
        let total = self.results.len().div_ceil(COLS).max(ROWS);
        let h = scrollbar_thumb_rect(bar, self.scroll, total, ROWS).map_or(bar.h, |t| t.h);
        let t = ((y - bar.y - h / 2.0) / (bar.h - h).max(1.0)).clamp(0.0, 1.0);
        (t * self.max_scroll() as f32).round() as usize
    }

    /// 搜索框的位置。
    pub(crate) fn search_rect(&self, r: Rect) -> Rect {
        Rect::new(r.x + PAD, r.y + 30.0, r.w - 2.0 * PAD, 22.0)
    }

    /// 手柄/键盘确认聚焦物品时直接发一整组进背包。
    pub(super) fn give_focused_item(
        &mut self,
        item: ItemId,
        reg: &ItemRegistry,
        p: &mut PlayerInv,
    ) {
        record_palette(&mut self.ops, item.0, PALETTE_GIVE);
        p.give(reg, full(reg, item));
    }

    /// 第 `i` 个结果格的位置（当前滚动位置下），供测试和提示定位。
    pub fn result_cell(&self, i: usize) -> Option<Rect> {
        self.cells(self.rect()).get(i).map(|c| c.0)
    }

    /// 第 `i` 个快捷栏格的位置。
    pub fn hotbar_cell(&self, i: usize) -> Rect {
        self.hotbar(self.rect())[i]
    }

    /// 垃圾格矩形。
    pub fn trash_cell(&self) -> Rect {
        self.trash(self.rect())
    }

    /// 搜索框的位置，测试和外壳用。
    pub fn search_box(&self) -> Rect {
        self.search_rect(self.rect())
    }

    /// 第 `i` 个外置分类标签的位置（创造页状态下）。
    pub fn tab_rect(&self, i: usize) -> Rect {
        self.tab_rects(self.rect())[i]
    }

    /// 滚动条槽的位置。
    pub fn bar_rect(&self) -> Rect {
        self.bar(self.rect())
    }

    /// 当前滚动了几行。
    pub fn scrolled(&self) -> usize {
        self.scroll
    }

    /// 当前标签下的物品。
    pub fn shown(&self) -> &[ItemId] {
        &self.results
    }

    /// 创造页里一次按下：照常在本地预测，同时记一条物品栏操作，见 `crate::slot_ops`。
    pub(crate) fn press(
        &mut self,
        b: Button,
        shift: bool,
        panel: Rect,
        reg: &ItemRegistry,
        p: &mut PlayerInv,
    ) {
        let (x, y) = self.pointer;
        if b == Button::Left {
            self.focused = self.search_rect(panel).contains(x, y);
        }
        if let Some(item) = self.item_at(panel) {
            let code = match (b, shift) {
                (Button::Left, true) => PALETTE_GIVE,
                (Button::Left, _) => PALETTE_LEFT,
                (Button::Middle, _) => PALETTE_FILL,
                (Button::Right, _) => PALETTE_RIGHT,
            };
            record_palette(&mut self.ops, item.0, code);
            match (b, shift) {
                (Button::Left, true) => {
                    p.give(reg, full(reg, item));
                }
                (Button::Left, false) if p.cursor.0.is_some() => p.cursor.0 = None,
                (Button::Left | Button::Middle, _) => p.cursor.0 = Some(full(reg, item)),
                (Button::Right, _) => {
                    let n = p.cursor.0.filter(|c| c.item == item).map_or(0, |c| c.count);
                    let n = (n + 1).min(reg.max_stack(item));
                    p.cursor.0 = Some(ItemStack::new(item, n));
                }
            }
        } else if self.trash(panel).contains(x, y) {
            record_palette(&mut self.ops, 0, PALETTE_TRASH);
            p.cursor.0 = None;
        } else if let Some(i) = self.hotbar(panel).iter().position(|r| r.contains(x, y)) {
            if b == Button::Middle {
                if let (Some(s), None) = (p.inv.get(i), p.cursor.0) {
                    clone_full(&mut self.ops, reg, &mut p.cursor, s);
                }
                return;
            }
            let at = Target {
                region: Region::Player,
                index: i,
            };
            record(
                &mut self.ops,
                at,
                KIND_CLICK,
                0,
                u8::from(b == Button::Right),
            );
            click_hotbar(reg, p, i, b);
        }
    }
}
