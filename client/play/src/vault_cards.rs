//! 手持工艺卡右键装配台或供料口：认种类、挑空卡位。

use crate::game::VoxelGame;
use mw_world::{BlockAccess, BlockRegistry};

impl VoxelGame {
    /// 拿着工艺卡右键装配台或供料口：种类对得上是 `Ok`（直接放），对不上给出该放哪。
    /// 别的方块或手上不是卡时为 `None`。
    pub fn online_card_use(
        &self,
        pos: mw_world::BlockPos,
        held: Option<mw_items::ItemStack>,
    ) -> Option<Result<(), String>> {
        let processing = match self.items().get(held?.item).key.as_str() {
            "vault_rcard_proc" => true,
            "vault_rcard_asm" => false,
            _ => return None,
        };
        let block = self.dim.streamer.world().block(pos)?;
        let name = self.registry().def(block)?.name.as_str();
        let port = match name {
            "base:vault_port_feed" => true,
            "base:vault_assembler" => false,
            _ => return None,
        };
        let wants = if processing {
            "play.vault.card_wants_port"
        } else {
            "play.vault.card_wants_asm"
        };
        Some(
            (processing == port)
                .then_some(())
                .ok_or_else(|| crate::i18n::tr(wants)),
        )
    }

    /// 放卡时按卡位内容挑第一个空位，连同给玩家的提示。
    pub fn online_card_slot(
        &self,
        cards: &[Option<mw_vault_host::RemoteCard>],
    ) -> (Option<u8>, String) {
        match cards.iter().position(Option::is_none) {
            Some(slot) => (Some(slot as u8), crate::i18n::tr("play.vault.card_put")),
            None => (None, crate::i18n::tr("play.vault.card_full")),
        }
    }
}
