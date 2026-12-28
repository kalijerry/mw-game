//! 联机接口和接入点的功能卡：手持卡右键装进去，潜行空手右键全部取出。

use crate::remote::WindowAsk;
use crate::{Survival, VoxelGame};
use mw_items::ItemStack;
use mw_vault_host::POINT_BLOCK;
use mw_vault_host::{port_batch, UpgradeCard, PORT_CARD_SLOTS, PORT_PERIOD_MS};
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

impl VoxelGame {
    /// 是不是能装功能卡的接口。
    pub fn online_card_port(&self, pos: BlockPos) -> bool {
        self.online_import_port(pos) || self.online_export_port(pos)
    }

    /// 是不是无线接入点。
    pub fn online_point(&self, pos: BlockPos) -> bool {
        let point = self.registry().lookup(POINT_BLOCK);
        point.is_some() && self.dim.streamer.world().block(pos) == point
    }

    /// 是不是导入口。
    pub fn online_import_port(&self, pos: BlockPos) -> bool {
        let port = self.registry().lookup("base:vault_port_in");
        port.is_some() && self.dim.streamer.world().block(pos) == port
    }

    /// 这次右键是不是往 `pos` 装手上的卡：接口收各种功能卡，接入点收增程件。
    pub fn fits_card(&self, pos: BlockPos, held: Option<ItemStack>) -> bool {
        let kind = held.and_then(|h| UpgradeCard::of(&self.items().get(h.item).key));
        kind.is_some_and(|k| match k {
            UpgradeCard::Range => self.online_point(pos),
            UpgradeCard::Invert => self.online_import_port(pos),
            UpgradeCard::Fuzzy | UpgradeCard::Craft => self.online_export_port(pos),
            _ => self.online_card_port(pos),
        })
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

    /// 装了容量卡或反相卡时，导入导出口名单的一行说明。
    pub fn port_list_notice(
        &self,
        import: bool,
        slots: u8,
        invert: bool,
        items: &[String],
    ) -> String {
        let name = |key: &String| {
            let id = self.items().id(key);
            id.map_or_else(
                || key.clone(),
                |id| crate::i18n::item_def_name(self.items().get(id)),
            )
        };
        let list = items.iter().map(name).collect::<Vec<_>>().join("、");
        let head = match (import, invert, items.is_empty()) {
            (true, _, true) => return crate::i18n::tr("play.vault.port_takes_all"),
            (true, true, false) => "play.vault.port_refuses",
            (true, false, false) => "play.vault.port_accepts",
            (false, _, _) => "play.vault.port_list",
        };
        let args = [
            ("items", list.as_str()),
            ("used", &items.len().to_string()),
            ("max", &slots.to_string()),
        ];
        crate::i18n::tr_args(head, &args)
    }

    /// 手上是不是便携流体盘。
    pub fn holds_fluid_disk(&self, held: Option<ItemStack>) -> bool {
        held.is_some_and(|h| self.items().get(h.item).key == mw_vault_host::PORTABLE_FLUID_ITEM)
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
        if let Some(hit) = target.filter(|_| input.use_pressed && self.holds_fluid_disk(held)) {
            let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
            if self.tank_here(at) {
                ask.vault = Some(at);
                ask.tank = None;
                return;
            }
        }
        let Some(hit) = target.filter(|_| input.use_pressed && self.takes_port_cards(held)) else {
            return;
        };
        let at = BlockPos::new(hit.cell.x, hit.cell.y, hit.cell.z);
        if self.online_card_port(at) || self.online_point(at) {
            ask.vault = Some(at);
        }
    }
}
