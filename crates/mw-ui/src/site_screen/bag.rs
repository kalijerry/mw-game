//! 站点页接上公用背包面板。

use mw_items::{ItemId, ItemRegistry, PlayerInv};

use super::SiteScreen;
use crate::action::UiAction;
use crate::bag_panel::{self, BagPanel};
use crate::draw::DrawList;
use crate::input::{Key, UiEvent};
use crate::slot_ops::SlotOp;

pub(crate) struct SiteBag {
    panel: BagPanel,
    /// 背包里能往这台设备放的东西，以及对应的页面按钮。
    puts: Vec<(ItemId, usize)>,
}

impl SiteScreen {
    /// 整个屏幕的尺寸。
    pub(super) fn full(&self) -> (f32, f32) {
        self.bag.as_ref().map_or(self.size, |b| b.panel.screen())
    }

    /// 在页面下方接上背包，页面挪到上半部分。
    pub(crate) fn set_bag(&mut self, capacity: usize, puts: Vec<(ItemId, usize)>) {
        let screen = self.full();
        let panel = match self.bag.take() {
            Some(b) if b.panel.capacity() == capacity => b.panel,
            _ => BagPanel::new(screen, capacity),
        };
        let used = bag_panel::height(capacity) + bag_panel::GAP;
        self.size = (screen.0, screen.1 - used);
        self.bag = Some(Box::new(SiteBag { panel, puts }));
        let layers = std::mem::take(&mut self.layers);
        self.relayout();
        if !layers.is_empty() {
            self.set_layers(layers);
        }
    }

    pub(super) fn place_bag(&mut self) {
        let under = self.rect.bottom();
        if let Some(b) = &mut self.bag {
            b.panel.place(under);
        }
    }

    /// 页面刷新时沿用旧页的背包，还没取走的格子操作不能丢。
    pub(crate) fn keep_bag(&mut self, old: &mut Self) {
        if let Some(b) = old.bag.take() {
            let (capacity, puts) = (b.panel.capacity(), b.puts.clone());
            self.bag = Some(b);
            self.size = old.size;
            self.set_bag(capacity, puts);
        }
    }

    /// 背包格的屏幕矩形，`index` 0 起是快捷栏。
    pub fn bag_rect(&self, index: usize) -> Option<crate::draw::Rect> {
        self.bag.as_ref()?.panel.slot_rect(index)
    }

    pub(crate) fn event_with_bag(
        &mut self,
        ev: &UiEvent,
        reg: &ItemRegistry,
        player: &mut PlayerInv,
    ) -> Vec<UiAction> {
        if let Some(b) = &mut self.bag {
            let taken = b.panel.event(ev, reg, player, &b.puts, self.rect);
            self.sounds.extend(b.panel.take_sounds());
            if let Some(actions) = taken {
                return actions;
            }
        }
        let actions = self.event(ev);
        // 从关闭按钮走时，手上的东西照样先回背包。
        match &mut self.bag {
            Some(b) if actions.contains(&UiAction::Closed) && player.cursor.0.is_some() => {
                let escape = UiEvent::Key(Key::Escape);
                let closing = b.panel.event(&escape, reg, player, &[], self.rect);
                closing.unwrap_or(actions)
            }
            _ => actions,
        }
    }

    pub(crate) fn draw_bag(&self, reg: &ItemRegistry, player: &PlayerInv, out: &mut DrawList) {
        if let Some(b) = &self.bag {
            b.panel.draw(reg, player, out);
            b.panel.draw_held(reg, player, out);
        }
    }

    pub(crate) fn take_ops(&mut self) -> Vec<SlotOp> {
        self.bag
            .as_mut()
            .map_or_else(Vec::new, |b| b.panel.take_ops())
    }
}
