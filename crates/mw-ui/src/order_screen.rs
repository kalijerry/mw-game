//! 下单窗口：选数量、看计划、看订单进度。
//!
//! 界面不认识库网。“下一步”交出 [`UiAction::OrderPlan`]，外壳算好后调 [`OrderScreen::show_plan`]；
//! “开始”交出 [`UiAction::OrderStart`]，之后外壳用 [`OrderScreen::show_jobs`] 换成订单列表。

mod draw;
mod events;
mod jobs;

use std::collections::HashMap;

use crate::action::UiAction;
use crate::anim::{Tween, VALUE_DURATION};
use crate::draw::Rect;
use crate::input::{Button, Key, UiEvent};
use crate::theme::*;
use crate::ui_audio::UiSound;

/// 计划里一种物品的账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanLine {
    pub item: u32,
    pub used: u64,
    pub missing: u64,
    pub made: u64,
}

/// 订单列表里的一行。文字由外壳译好。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderLine {
    pub id: u64,
    pub item: u32,
    pub qty: u64,
    pub done: u64,
    pub total: u64,
    pub status: String,
    /// 卡住了，状态用警示色。
    pub stuck: bool,
    /// 按钮文字：撤单、放弃或清除。
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OrderPage {
    Amount,
    Plan {
        lines: Vec<PlanLine>,
        ready: bool,
        /// 同一成型车间按计划顺序的换模次数与等待游戏毫秒。
        forming_wait: Option<(u32, u32)>,
    },
    Jobs(Vec<OrderLine>),
}

/// 一次下单最多的数量。
pub const MAX_ORDER: u64 = 99_999;
/// 加减按钮的步长，上排减、下排加。
const STEPS: [u64; 4] = [1, 10, 100, 1000];
const WIDTH: f32 = 340.0;
const HEIGHT: f32 = 262.0;
const ROW: f32 = 42.0;
pub(crate) const VISIBLE: usize = 4;

pub struct OrderScreen {
    item: u32,
    amount: u64,
    /// 可选的当前库存读数，供数量页对齐显示。
    stock: Option<u64>,
    /// 还没敲过数字时，第一个数字替换默认值。
    fresh: bool,
    page: OrderPage,
    first: usize,
    /// 在制订单进度条平滑插值通道（仅影响视觉，不影响逻辑状态）。
    tweens: HashMap<u64, Tween>,
    reduced_motion: bool,
    rect: Rect,
    size: (f32, f32),
    pointer: (f32, f32),
    sounds: Vec<UiSound>,
}

impl OrderScreen {
    pub fn new(size: (f32, f32), item: u32) -> Self {
        let rect = Rect::new(
            ((size.0 - WIDTH) / 2.0).floor().max(0.0),
            ((size.1 - HEIGHT) / 2.0).floor().max(0.0),
            WIDTH,
            HEIGHT,
        );
        Self {
            item,
            amount: 1,
            stock: None,
            fresh: true,
            page: OrderPage::Amount,
            first: 0,
            tweens: HashMap::new(),
            reduced_motion: false,
            rect,
            size,
            pointer: (0.0, 0.0),
            sounds: Vec::new(),
        }
    }

    /// 设置当前目标物品在库网中的库存数量。
    pub fn set_stock(&mut self, stock: Option<u64>) {
        self.stock = stock;
    }

    /// 设置是否开启「减弱动态效果」（进度条直接跳变，零缓动）。
    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
    }

    /// 推进在制订单进度条缓动，返回本帧是否产生视觉变化。
    pub fn tick(&mut self, dt: f32, reduced_motion: bool) -> bool {
        self.reduced_motion = reduced_motion;
        let mut changed = false;
        for tw in self.tweens.values_mut() {
            changed |= tw.step(dt, reduced_motion);
        }
        changed
    }

    pub(super) fn progress_frac(&self, line: &OrderLine) -> f32 {
        let raw = if line.total == 0 {
            0.0
        } else {
            (line.done as f32 / line.total as f32).clamp(0.0, 1.0)
        };
        self.tweens
            .get(&line.id)
            .map_or(raw, |t| t.value().clamp(0.0, 1.0))
    }

    /// 取出并清空本页待播放的界面音效事件。
    pub fn take_sounds(&mut self) -> Vec<UiSound> {
        std::mem::take(&mut self.sounds)
    }

    pub fn item(&self) -> u32 {
        self.item
    }

    pub fn amount(&self) -> u64 {
        self.amount
    }

    pub fn page(&self) -> &OrderPage {
        &self.page
    }

    /// 仅数量输入页拦截字母与退格键，计划预览与订单进度页释放窗口热键。
    pub fn typing(&self) -> bool {
        matches!(self.page, OrderPage::Amount)
    }

    pub fn show_plan(&mut self, lines: Vec<PlanLine>, ready: bool) {
        self.show_plan_with_forming_wait(lines, ready, None);
    }

    /// 显示计划及可用的成型车间换模预览。
    pub fn show_plan_with_forming_wait(
        &mut self,
        lines: Vec<PlanLine>,
        ready: bool,
        forming_wait: Option<(u32, u32)>,
    ) {
        self.page = OrderPage::Plan {
            lines,
            ready,
            forming_wait: forming_wait.filter(|&(changes, _)| ready && changes > 0),
        };
        self.first = 0;
    }

    pub fn show_jobs(&mut self, lines: Vec<OrderLine>) {
        if !matches!(self.page, OrderPage::Jobs(_)) {
            self.first = 0;
        }
        let mut active_ids = std::collections::HashSet::with_capacity(lines.len());
        for l in &lines {
            let target = if l.total == 0 {
                0.0
            } else {
                (l.done as f32 / l.total as f32).clamp(0.0, 1.0)
            };
            active_ids.insert(l.id);
            let tw = self
                .tweens
                .entry(l.id)
                .or_insert_with(|| Tween::new(target, VALUE_DURATION));
            if self.reduced_motion {
                tw.snap(target);
            } else {
                tw.set_target(target);
            }
        }
        self.tweens.retain(|id, _| active_ids.contains(id));
        self.page = OrderPage::Jobs(lines);
        self.first = self.first.min(self.max_first());
    }

    fn rows(&self) -> usize {
        match &self.page {
            OrderPage::Amount => 0,
            OrderPage::Plan { lines, .. } => lines.len(),
            OrderPage::Jobs(lines) => lines.len(),
        }
    }

    fn max_first(&self) -> usize {
        self.rows().saturating_sub(VISIBLE)
    }

    pub fn input_rect(&self) -> Rect {
        Rect::new(self.rect.x + 70.0, self.rect.y + 86.0, 200.0, 28.0)
    }

    /// 第 `i` 个加减按钮：0–3 减，4–7 加。
    pub fn step_rect(&self, i: usize) -> Rect {
        let w = (WIDTH - 2.0 * PAD - 3.0 * 6.0) / 4.0;
        let y = if i < 4 { 48.0 } else { 126.0 };
        Rect::new(
            self.rect.x + PAD + (i % 4) as f32 * (w + 6.0),
            self.rect.y + y,
            w,
            26.0,
        )
    }

    /// 底部右侧的主按钮：下一步或开始。
    pub fn confirm_rect(&self) -> Rect {
        Rect::new(
            self.rect.right() - PAD - 120.0,
            self.rect.bottom() - PAD - 26.0,
            120.0,
            26.0,
        )
    }

    /// 数量页上“常备”按钮，在主按钮上方。
    pub fn keep_rect(&self) -> Rect {
        let c = self.confirm_rect();
        Rect::new(c.x, c.y - c.h - 8.0, c.w, c.h)
    }

    /// 底部左侧：取消或返回。
    pub fn back_rect(&self) -> Rect {
        let c = self.confirm_rect();
        Rect::new(self.rect.x + PAD, c.y, c.w, c.h)
    }

    /// 可见第 `row` 行。
    pub fn row_rect(&self, row: usize) -> Rect {
        let top = match &self.page {
            OrderPage::Plan {
                forming_wait: Some(_),
                ..
            } => 48.0,
            _ => 30.0,
        };
        Rect::new(
            self.rect.x + PAD,
            self.rect.y + top + row as f32 * ROW,
            WIDTH - 2.0 * PAD,
            ROW - 4.0,
        )
    }

    /// 订单行右端的按钮。
    pub fn cancel_rect(&self, row: usize) -> Rect {
        let r = self.row_rect(row);
        Rect::new(r.right() - 62.0, r.y + 7.0, 56.0, 22.0)
    }

    fn set_amount(&mut self, n: u64) {
        self.amount = n.clamp(1, MAX_ORDER);
    }

    fn plan_action(&self) -> Vec<UiAction> {
        vec![UiAction::OrderPlan {
            item: self.item,
            qty: self.amount,
        }]
    }
}

#[cfg(test)]
mod tests;
