//! 储罐页接上公用背包面板：只用来看和整理背包。

use mw_items::{ItemRegistry, PlayerInv};

use super::{frame, TankScreen};
use crate::action::UiAction;
use crate::bag_panel::BagPanel;
use crate::draw::DrawList;
use crate::input::{Key, UiEvent};
use crate::slot_ops::SlotOp;

impl TankScreen {
    /// 整个屏幕的尺寸。
    pub(super) fn full(&self) -> (f32, f32) {
        self.bag.as_ref().map_or(self.size, |b| b.screen())
    }

    /// 接上背包：页面下方放得下就放下方，否则放右侧。
    pub(crate) fn set_bag(&mut self, capacity: usize) {
        let screen = self.full();
        let mut bag = BagPanel::new(screen, capacity);
        self.size = bag.fit(frame(screen, self.rows.len()).h);
        self.rect = frame(self.size, self.rows.len());
        bag.place(self.rect);
        self.bag = Some(Box::new(bag));
    }

    /// 页面刷新时沿用旧页的背包，还没取走的格子操作不能丢。
    pub(crate) fn keep_bag(&mut self, old: &mut Self) {
        if let Some(mut b) = old.bag.take() {
            self.size = old.size;
            self.rect = frame(self.size, self.rows.len());
            b.place(self.rect);
            self.bag = Some(b);
        }
    }

    pub(crate) fn event_with_bag(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let Some(b) = &mut self.bag {
            let taken = b.event(ev, reg, player, &[], self.rect);
            self.sounds.extend(b.take_sounds());
            if let Some(actions) = taken {
                return actions;
            }
        }
        let actions = self.event(ev);
        match &mut self.bag {
            Some(b) if actions.contains(&UiAction::Closed) && player.cursor.0.is_some() => {
                let escape = UiEvent::Key(Key::Escape);
                let closing = b.event(&escape, reg, player, &[], self.rect);
                closing.unwrap_or(actions)
            }
            _ => actions,
        }
    }

    pub(crate) fn draw_bag(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        if let Some(b) = &self.bag {
            b.draw(reg, player, out);
            b.draw_held(reg, player, out);
        }
    }

    pub(crate) fn take_ops(&mut self) -> Vec<SlotOp> {
        self.bag.as_mut().map_or_else(Vec::new, |b| b.take_ops())
    }
}
