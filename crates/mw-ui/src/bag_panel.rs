//! 机器窗口带的背包和快捷栏，站点页、储罐页共用。
//!
//! 高度够就接在窗口下方；放不下摆在右侧。界面最小尺寸（`content_min`）两种都摆得开。
//!
//! 格子交互沿用 [`SlotPanel`]，记下的操作由宿主翻成动作。往设备里放料只交出
//! [`UiAction::SitePress`]：Shift 点背包格，或把手上拿着的东西点到、拖到设备窗口上。
//! 放之前手上的东西先回背包，扣多少仍由页面按钮决定。

use mw_items::player::HOTBAR;
use mw_items::{ItemId, ItemRegistry, PlayerInv};

use crate::action::UiAction;
use crate::draw::{DrawList, Rect};
use crate::input::{Button, Key, UiEvent};
use crate::slot_ops::{record, SlotOp, KIND_GRID_CLEAR};
use crate::slot_view::{draw_locks, draw_pointer, draw_slots};
use crate::slots::{Region, SlotEvent, SlotPanel, Target};
use crate::theme::{PAD, SLOT_SIZE};
use crate::ui_audio::UiSound;

mod containers;
#[cfg(test)]
mod tests;

use containers::Main;

const COLS: usize = 9;
const PITCH: f32 = SLOT_SIZE + 2.0;
const HEAD: f32 = 26.0;
/// 主背包与快捷栏之间的空隙。
const SPLIT: f32 = 6.0;
/// 背包接在下方时，屏幕上下至少各留这么多。
const MARGIN: f32 = 8.0;
/// 背包面板与上方窗口之间的空隙。
pub(crate) const GAP: f32 = 4.0;

pub(crate) struct BagPanel {
    panel: SlotPanel,
    rect: Rect,
    screen: (f32, f32),
    capacity: usize,
    /// 手上的东西是从哪一格拿起的。
    from: Option<usize>,
    /// 这次按下时刚拿起：拖到设备上松开就放进去。
    lifted: bool,
    /// 摆在窗口右侧而不是下方。
    side: bool,
}

fn main_rows(capacity: usize) -> usize {
    capacity.saturating_sub(HOTBAR).div_ceil(COLS)
}

const WIDTH: f32 = COLS as f32 * PITCH - 2.0 + 2.0 * PAD;

fn height(capacity: usize) -> f32 {
    HEAD + (main_rows(capacity) + 1) as f32 * PITCH + SPLIT + PAD
}

impl BagPanel {
    pub(crate) fn new(screen: (f32, f32), capacity: usize) -> Self {
        let mut bag = Self {
            panel: SlotPanel::new(Vec::new()),
            rect: Rect::default(),
            screen,
            capacity,
            from: None,
            lifted: false,
            side: false,
        };
        bag.place(Rect::new(0.0, 0.0, screen.0, screen.1));
        bag
    }

    /// 按窗口自然高度决定背包摆下方还是右侧，返回留给窗口排版的区域。
    pub(crate) fn fit(&mut self, window_h: f32) -> (f32, f32) {
        let (w, h) = self.screen;
        let below = height(self.capacity) + GAP;
        self.side = window_h + below + 2.0 * MARGIN > h;
        if self.side {
            (w - WIDTH - GAP, h)
        } else {
            (w, h - below)
        }
    }

    pub(crate) fn screen(&self) -> (f32, f32) {
        self.screen
    }

    pub(crate) fn capacity(&self) -> usize {
        self.capacity
    }

    /// 贴着窗口的底边或右边摆；放不下时贴屏幕边。
    pub(crate) fn place(&mut self, window: Rect) {
        let (w, h) = (WIDTH, height(self.capacity));
        let (x, y) = if self.side {
            (window.right() + GAP, window.y)
        } else {
            (((self.screen.0 - w) / 2.0).floor(), window.bottom() + GAP)
        };
        let x = x.min(self.screen.0 - w).max(0.0);
        let y = y.min(self.screen.1 - h).max(0.0);
        self.rect = Rect::new(x, y, w, h);
        let at = |col: usize, row_y: f32| {
            Rect::new(x + PAD + col as f32 * PITCH, row_y, SLOT_SIZE, SLOT_SIZE)
        };
        let player = |index| Target {
            region: Region::Player,
            index,
        };
        let top = y + HEAD;
        let main = self.capacity.saturating_sub(HOTBAR);
        let mut slots: Vec<_> = (0..main)
            .map(|i| {
                let row_y = top + (i / COLS) as f32 * PITCH;
                (at(i % COLS, row_y), player(HOTBAR + i))
            })
            .collect();
        let bar_y = top + main_rows(self.capacity) as f32 * PITCH + SPLIT;
        slots.extend((0..HOTBAR.min(self.capacity)).map(|i| (at(i, bar_y), player(i))));
        self.panel.slots = slots;
    }

    /// 背包格的屏幕矩形，`index` 0 起是快捷栏。
    pub(crate) fn slot_rect(&self, index: usize) -> Option<Rect> {
        let mut slots = self.panel.slots.iter();
        slots.find(|(_, t)| t.index == index).map(|&(r, _)| r)
    }

    pub(crate) fn take_ops(&mut self) -> Vec<SlotOp> {
        std::mem::take(&mut self.panel.ops)
    }

    pub(crate) fn take_sounds(&mut self) -> Vec<UiSound> {
        self.panel.take_sounds()
    }

    fn forward(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let mut actions = Vec::new();
        for e in self.panel.event(ev, reg, &mut Main(player)) {
            match e {
                SlotEvent::Dropped(s) => actions.push(UiAction::Drop(s)),
                SlotEvent::ToggleLock(i) => player.toggle_lock(i),
                _ => {}
            }
        }
        actions
    }

    /// 手上的东西放回背包：优先原来那格，再找同种或空格。
    fn put_back(&mut self, reg: &ItemRegistry, player: &mut PlayerInv) -> bool {
        let Some(held) = player.cursor.0 else {
            return true;
        };
        let fits = |i: &usize| {
            let slot = player.inv.get(*i);
            slot.is_none_or(|s| s.item == held.item)
        };
        let first = self.from.filter(fits);
        let Some(index) = first.or_else(|| (0..self.capacity).find(fits)) else {
            return false;
        };
        let Some(r) = self.slot_rect(index) else {
            return false;
        };
        let pointer = self.panel.pointer;
        self.panel.pointer = (r.x + 1.0, r.y + 1.0);
        let button = Button::Left;
        let press = UiEvent::Press {
            button,
            shift: false,
        };
        self.forward(&press, reg, player);
        self.forward(&UiEvent::Release { button }, reg, player);
        self.panel.pointer = pointer;
        player.cursor.0.is_none()
    }

    /// 处理背包和手上物品相关的事件；返回 `None` 表示交给上方窗口处理。
    ///
    /// `puts` 是页面上能放的东西与对应按钮，`window` 是上方设备窗口。
    pub(crate) fn event(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
        puts: &[(ItemId, usize)],
        window: Rect,
    ) -> Option<Vec<UiAction>> {
        let press_of = |item: ItemId| puts.iter().find(|p| p.0 == item).map(|p| p.1);
        let held = player.cursor.0;
        match *ev {
            UiEvent::Move { .. } => {
                self.forward(ev, reg, player);
                None
            }
            UiEvent::Press { button, shift } => {
                self.lifted = false;
                let (x, y) = self.panel.pointer;
                if let Some(t) = self.panel.hit() {
                    let stack = player.inv.get(t.index);
                    if shift && button == Button::Left && held.is_none() {
                        if let Some(i) = stack.and_then(|s| press_of(s.item)) {
                            return Some(vec![UiAction::SitePress(i)]);
                        }
                    }
                    let actions = self.forward(ev, reg, player);
                    if held.is_none() && player.cursor.0.is_some() {
                        self.lifted = true;
                        self.from = Some(t.index);
                    }
                    return Some(actions);
                }
                let c = held?;
                if window.contains(x, y) {
                    let target = press_of(c.item).filter(|_| button == Button::Left);
                    return match target {
                        Some(i) if self.put_back(reg, player) => Some(vec![UiAction::SitePress(i)]),
                        // 放不了的东西点在窗口上不丢，页签和按钮照常可点。
                        _ => None,
                    };
                }
                if self.rect.contains(x, y) {
                    return Some(Vec::new());
                }
                Some(self.forward(ev, reg, player))
            }
            UiEvent::Release { button } => {
                let lifted = std::mem::take(&mut self.lifted);
                let (x, y) = self.panel.pointer;
                let target = player.cursor.0.and_then(|c| press_of(c.item));
                if let Some(i) = target {
                    let onto = lifted && button == Button::Left && window.contains(x, y);
                    if onto && self.put_back(reg, player) {
                        return Some(vec![UiAction::SitePress(i)]);
                    }
                }
                self.forward(ev, reg, player);
                None
            }
            UiEvent::DoubleClick { .. }
            | UiEvent::Key(Key::Number(_) | Key::SwapHands | Key::Drop | Key::DropStack) => {
                self.panel.hit()?;
                Some(self.forward(ev, reg, player))
            }
            UiEvent::Key(Key::Escape | Key::Inventory) => {
                let mut actions = Vec::new();
                if let Some(c) = player.cursor.0.take() {
                    let at = Target {
                        region: Region::Player,
                        index: 0,
                    };
                    record(&mut self.panel.ops, at, KIND_GRID_CLEAR, 0, 0);
                    actions.extend(player.give(reg, c).map(UiAction::Drop));
                }
                actions.push(UiAction::Closed);
                Some(actions)
            }
            _ => None,
        }
    }

    pub(crate) fn draw(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        crate::widgets::panel(out, self.rect, &crate::i18n::tr("ui.machine.inventory"));
        let stack = |t: Target| player.inv.get(t.index);
        let held = |t: Target| t.index == player.selected;
        draw_slots(out, reg, &self.panel, &stack, &held);
        draw_locks(out, &self.panel, &player.locked);
    }

    /// 手上的物品和悬停提示，最后画。
    pub(crate) fn draw_held(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        let stack = |t: Target| player.inv.get(t.index);
        draw_pointer(out, reg, &self.panel, player.cursor, &stack, self.screen);
    }
}
