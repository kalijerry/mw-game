//! 背包升级小窗里的内容：格子里画什么、按钮和说明。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};

use super::InventoryScreen;
use crate::draw::{Align, DrawList};
use crate::inventory_layout::{Bag, Layout};
use crate::slots::{Region, SlotPanel, Target, FILTER_MODE, FILTER_STRIDE, FILTER_SWITCH};
use crate::theme::*;
use crate::widgets::{draw_button, ButtonOptions, ButtonState, ButtonVariant};

/// 升级格里是升级件，名单格里是名单上的物品。
pub(super) fn stack(reg: &ItemRegistry, player: &PlayerInv, t: Target) -> Option<ItemStack> {
    let list = player.pack_upgrades(reg);
    let key = match t.region {
        Region::PackUpgrade => list.get(t.index)?.kind.key(),
        _ => {
            let u = list.get(t.index / FILTER_STRIDE)?;
            u.filter.get(t.index % FILTER_STRIDE)?
        }
    };
    Some(ItemStack::new(reg.id(key)?, 1))
}

impl InventoryScreen {
    /// 说明、选中框和两个按钮，画在格子上面。
    pub(super) fn draw_settings(
        &self,
        reg: &ItemRegistry,
        player: &PlayerInv,
        view: &SlotPanel,
        layout: &Layout,
        out: &mut DrawList,
    ) {
        let Some(b) = layout.up_box.filter(|_| !layout.compact_diet) else {
            return;
        };
        let bag = Bag::of(reg, player, self.config);
        let (x, y) = bag.hint_at(b);
        out.text(
            x,
            y,
            crate::i18n::tr("ui.inv.pack_hint"),
            TITLE_SIZE - 3.0,
            TEXT_DIM,
            Align::Left,
        );
        let list = player.pack_upgrades(reg);
        let Some(u) = bag.config.and_then(|i| list.get(i)) else {
            return;
        };
        for &(rect, t) in &view.slots {
            if t.region == Region::PackUpgrade && Some(t.index) == bag.config {
                crate::widgets::draw_focus_ring(out, rect);
            }
            if t.region != Region::PackFilter {
                continue;
            }
            let (key, active) = match t.index % FILTER_STRIDE {
                FILTER_MODE if u.except => ("ui.inv.pack_except", true),
                FILTER_MODE => ("ui.inv.pack_only", false),
                FILTER_SWITCH if u.enabled => ("ui.inv.pack_on", true),
                FILTER_SWITCH => ("ui.inv.pack_off", false),
                _ => continue,
            };
            let opts = ButtonOptions {
                variant: if active {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Secondary
                },
                state: ButtonState {
                    hover: rect.contains(view.pointer.0, view.pointer.1),
                    ..ButtonState::default()
                },
                ..ButtonOptions::default()
            };
            draw_button(out, rect, &crate::i18n::tr(key), &opts);
        }
    }
}
