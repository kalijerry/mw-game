//! 联机导入口和导出口的加速卡：手持卡右键装进去，潜行空手右键全部取出。

use crate::remote::WindowAsk;
use crate::{Survival, VoxelGame};
use mw_items::ItemStack;
use mw_vault_host::{port_batch, PORT_CARD_SLOTS, PORT_PERIOD_MS, SPEED_CARD};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 是不是能装加速卡的接口。
    pub fn online_card_port(&self, pos: BlockPos) -> bool {
        self.online_import_port(pos) || self.online_export_port(pos)
    }

    /// 是不是导入口。
    pub fn online_import_port(&self, pos: BlockPos) -> bool {
        let port = self.registry().lookup("base:vault_port_in");
        port.is_some() && self.dim.streamer.world().block(pos) == port
    }

    /// 手上是不是加速卡。
    pub fn holds_speed_card(&self, held: Option<ItemStack>) -> bool {
        held.is_some_and(|h| self.items().get(h.item).key == SPEED_CARD)
    }

    /// 这次右键是不是要把卡取出来：潜行且空手。
    pub fn takes_port_cards(&self, held: Option<ItemStack>) -> bool {
        held.is_none() && self.player.body.crouching
    }

    /// 接口里现在的加速卡和对应速度。
    pub fn port_speed_notice(&self, import: bool, cards: u8) -> String {
        let port = match import {
            true => "play.vault.port_in_name",
            false => "play.vault.port_out_name",
        };
        crate::i18n::tr_args(
            "play.vault.port_speed",
            &[
                ("port", &crate::i18n::tr(port)),
                ("cards", &cards.to_string()),
                ("max", &PORT_CARD_SLOTS.to_string()),
                (
                    "rate",
                    &(u64::from(port_batch(cards)) * 1000 / PORT_PERIOD_MS).to_string(),
                ),
            ],
        )
    }

    /// 潜行右键不算“使用方块”，空手对着接口时另行认出来。
    pub(crate) fn ask_port_cards(
        &self,
        input: &mw_player::FrameInput,
        target: Option<mw_player::Hit>,
        survival: Option<&Survival<'_>>,
        ask: &mut WindowAsk,
    ) {
        let held = survival.and_then(|s| s.inv.held());
        let Some(hit) = target.filter(|_| input.use_pressed && self.takes_port_cards(held)) else {
            return;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        if self.online_card_port(at) {
            ask.vault = Some(at);
        }
    }
}
