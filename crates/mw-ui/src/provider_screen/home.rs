//! 装配台和供料口自己的窗口：上面几行现状和这一台的卡位，下面接背包和快捷栏。
//!
//! 背包里的卡可以 Shift 点、拿起来点到或拖到窗口上，交出 [`UiAction::CardPut`]。

use mw_items::{ItemRegistry, PlayerInv};

use super::*;
use crate::bag_panel::BagPanel;
use crate::draw::DrawList;
use crate::slot_ops::SlotOp;

/// 工艺卡的物品键：加工卡和装配卡。
const CARDS: [&str; 2] = ["vault_rcard_proc", "vault_rcard_asm"];
/// 状态行的行高。
pub(super) const LINE: f32 = 16.0;
const HOME_W: f32 = 440.0;
const TITLE_H: f32 = 30.0;

/// 单台窗口比列表多出来的内容。
pub(super) struct Home {
    pub(super) lines: Vec<String>,
    bag: BagPanel,
    /// 手上的卡是从背包哪一格拿起的。
    picked: Option<usize>,
}

fn frame(screen: (f32, f32), lines: usize) -> (f32, f32) {
    let h = TITLE_H + lines as f32 * LINE + GROUP_H + PAD;
    (HOME_W.min(screen.0), h)
}

fn centered(area: (f32, f32), (w, h): (f32, f32)) -> Rect {
    let x = ((area.0 - w) / 2.0).floor().max(0.0);
    Rect::new(x, ((area.1 - h) / 2.0).floor().max(0.0), w, h)
}

impl ProviderScreen {
    /// 单台窗口。`group` 是这一台的卡位，`lines` 是现状和放卡说明，`capacity` 是背包格数。
    pub(crate) fn home(
        size: (f32, f32),
        group: CardGroup,
        lines: Vec<String>,
        capacity: usize,
    ) -> Self {
        let mut screen = Self::new(size, vec![group]);
        let mut bag = BagPanel::new(size, capacity);
        let want = frame(size, lines.len());
        let area = bag.fit(want.1);
        screen.rect = centered(area, want);
        bag.place(screen.rect);
        screen.home = Some(Box::new(Home {
            lines,
            bag,
            picked: None,
        }));
        screen
    }

    /// 这是不是单台窗口。
    pub fn is_home(&self) -> bool {
        self.home.is_some()
    }

    /// 单台窗口里背包第 `index` 格的位置。
    pub fn bag_slot_rect(&self, index: usize) -> Option<Rect> {
        self.home.as_ref()?.bag.slot_rect(index)
    }

    /// 单台窗口换上新内容；背包里还没取走的操作不丢。
    pub(crate) fn set_home(&mut self, group: CardGroup, lines: Vec<String>) {
        let size = self.size;
        let want = frame(size, lines.len());
        if let Some(home) = &mut self.home {
            if home.lines.len() != lines.len() {
                let area = home.bag.fit(want.1);
                self.rect = centered(area, want);
                home.bag.place(self.rect);
            }
            home.lines = lines;
        }
        self.set_groups(vec![group]);
    }

    pub(crate) fn event_with_bag(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        let pointer = match *ev {
            UiEvent::Move { x, y } => (x, y),
            _ => self.pointer,
        };
        let Some(home) = &mut self.home else {
            return self.event_with_items(ev, reg);
        };
        if matches!(ev, UiEvent::Press { .. }) && player.cursor.0.is_none() {
            home.picked = (0..player.inv.len()).find(|&i| {
                let rect = home.bag.slot_rect(i);
                rect.is_some_and(|r| r.contains(pointer.0, pointer.1))
            });
        }
        let cards: Vec<_> = CARDS.iter().filter_map(|k| Some((reg.id(k)?, 0))).collect();
        let taken = home.bag.event(ev, reg, player, &cards, self.rect);
        self.sounds.extend(home.bag.take_sounds());
        let picked = home.picked;
        match taken {
            Some(actions) if actions.contains(&UiAction::SitePress(0)) => {
                let is_card = |i: &usize| {
                    let stack = player.inv.get(*i);
                    stack.is_some_and(|s| cards.iter().any(|c| c.0 == s.item))
                };
                let slots = &self.groups[0].slots;
                let under = self.hit().map(|h| h.1).filter(|&s| slots[s].is_none());
                let slot = under.or_else(|| slots.iter().position(Option::is_none));
                match (slot, picked.filter(is_card)) {
                    (Some(slot), Some(bag)) => {
                        self.sounds.push(UiSound::Click);
                        vec![UiAction::CardPut {
                            group: 0,
                            slot,
                            bag,
                        }]
                    }
                    _ => Vec::new(),
                }
            }
            Some(actions) => actions,
            None => {
                // 手上拿着东西时点窗口里的格子不取卡也不放卡。
                if player.cursor.0.is_some() && matches!(ev, UiEvent::Press { .. }) {
                    return Vec::new();
                }
                let actions = self.event_with_items(ev, reg);
                let closing = actions.contains(&UiAction::Closed) && player.cursor.0.is_some();
                match &mut self.home {
                    Some(home) if closing => {
                        let escape = UiEvent::Key(Key::Escape);
                        let done = home.bag.event(&escape, reg, player, &[], self.rect);
                        done.unwrap_or(actions)
                    }
                    _ => actions,
                }
            }
        }
    }

    pub(crate) fn draw_bag(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        if let Some(home) = &self.home {
            home.bag.draw(reg, player, out);
            home.bag.draw_held(reg, player, out);
        }
    }

    pub(crate) fn take_ops(&mut self) -> Vec<SlotOp> {
        let home = self.home.as_mut();
        home.map_or_else(Vec::new, |h| h.bag.take_ops())
    }
}
