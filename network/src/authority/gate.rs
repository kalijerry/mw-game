//! 放置前置条件：取服务端的规则来源，以及谁能摆炸药；被拒时用系统公告告诉玩家缺什么。

use super::recovery::{Refusal, RefuseRule};
use super::state::AuthorityState;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_mod_blast::{CHARGE_BLOCK, CHARGE_LIT_BLOCK};
use mw_session::PlayerId;
use mw_world::BlockId;

impl AuthorityState {
    /// 当前放置规则的副本；没装工厂线或玩法包时为 `None`，即不设限。
    pub(super) fn place_rules(&self) -> Option<mw_packs::PlaceRules> {
        self.factory.as_ref().and_then(|f| f.place_rules())
    }

    /// 放置被前置条件挡下时发一条系统公告。研究是全队共享的，公开无妨。
    pub(super) fn notice_blocked(&mut self, why: &str) {
        let _ = self.online.chat.system_notice(format!("放置被拒绝：{why}"));
    }

    /// 单块放置被炸药规则挡下时，用现有回执记录对应的规则。
    pub(super) fn gate_player_charges(
        &mut self,
        player: PlayerId,
        placed: &[([Coord; 3], BlockId)],
    ) -> Result<(), Refusal> {
        if let Some((rule, why)) = self.charge_blocks_denial(player, placed) {
            self.notice_blocked(why);
            return Err(Refusal::of(rule));
        }
        Ok(())
    }

    /// 要放下的方块里有炸药时，按服务器的炸药开关核对；点着的炸药只能点出来，不能直接摆。
    pub(super) fn gate_charges(
        &mut self,
        player: PlayerId,
        placed: &[([Coord; 3], BlockId)],
    ) -> Result<()> {
        let denied = self.charge_blocks_denial(player, placed);
        self.report_charge_denial(denied)
    }

    /// 同一条规则，按方块全名核对；管理命令直接写方块时走这里。
    pub(super) fn gate_charge_name(&mut self, player: PlayerId, name: &str) -> Result<()> {
        let denied = self.charge_denial(player, name);
        self.report_charge_denial(denied)
    }

    fn charge_blocks_denial(
        &self,
        player: PlayerId,
        placed: &[([Coord; 3], BlockId)],
    ) -> Option<(RefuseRule, &'static str)> {
        [CHARGE_LIT_BLOCK, CHARGE_BLOCK]
            .into_iter()
            .filter(|name| {
                self.catalog
                    .block_table
                    .id(name)
                    .is_some_and(|id| placed.iter().any(|&(_, block)| block == id))
            })
            .find_map(|name| self.charge_denial(player, name))
    }

    fn charge_denial(&self, player: PlayerId, name: &str) -> Option<(RefuseRule, &'static str)> {
        match name {
            CHARGE_LIT_BLOCK => Some((RefuseRule::NotPlaceable, "点着的炸药不能直接摆放")),
            CHARGE_BLOCK => self
                .blast_denied(player)
                .map(|why| (RefuseRule::NoAccess, why)),
            _ => None,
        }
    }

    fn report_charge_denial(&mut self, denied: Option<(RefuseRule, &'static str)>) -> Result<()> {
        if let Some((_, why)) = denied {
            self.notice_blocked(why);
            return Err(anyhow!("rejected: {why}"));
        }
        Ok(())
    }
}
