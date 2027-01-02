//! 未启用 `combat` 特性时的空接线：服务端只保留底座，战斗包按普通休眠包处理。

use crate::authority::state::AuthorityState;
use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_runtime::{PackPlan, StateStore};

// 纯底座确定性战斗辅助（下落暴击、盾牌格挡、击退向量）见同级模块 `combat::base_combat`。

pub(in crate::authority) struct CombatServer(std::convert::Infallible);

impl CombatServer {
    pub(in crate::authority) fn save(&self, _: &mut dyn StateStore) -> Result<()> {
        match self.0 {}
    }

    pub(in crate::authority) fn player_revived(
        &mut self,
        _: u64,
        _: mw_session::PlayerId,
        _: [f64; 3],
        _: &mut crate::authority::wildlife::Wildlife,
    ) {
        match self.0 {}
    }

    pub(in crate::authority) fn is_dormant(&self) -> bool {
        match self.0 {}
    }

    pub(in crate::authority) fn skip_dormant_to(&mut self, _: u64) {
        match self.0 {}
    }
}

pub(in crate::authority) mod attack {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn run(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> anyhow::Result<CommandReceipt> {
        anyhow::bail!("combat not wired")
    }
}

pub(in crate::authority) mod arrows {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn shoot(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> anyhow::Result<CommandReceipt> {
        anyhow::bail!("combat not wired")
    }
}

pub(in crate::authority) mod hound {
    use crate::authority::command::{AuthorityCommand, CommandReceipt};
    use crate::authority::state::AuthorityState;
    use mw_session::{Digest, OpId, PlayerId};

    pub(in crate::authority) fn feed(
        _: &mut AuthorityState,
        _: &[u8; 32],
        _: (PlayerId, OpId, u64, Digest),
        _: &AuthorityCommand,
    ) -> anyhow::Result<CommandReceipt> {
        anyhow::bail!("combat not wired")
    }
}

/// 与启用战斗时同形的命中记录；没有战斗就永远取不到。
#[derive(Clone, Copy)]
pub(in crate::authority) struct MobHit {
    pub at_ms: u64,
    pub mob: u64,
    pub player: mw_session::PlayerId,
    pub damage: u32,
    pub attacker_pos_mm: [Coord; 3],
    pub knockback_mm_s: [i32; 3],
}

impl AuthorityState {
    pub(in crate::authority) fn actor_feet(&self, _: u64) -> Option<[f64; 3]> {
        None
    }

    pub(in crate::authority) fn attack_cooldown_left(
        &self,
        _: mw_session::PlayerId,
    ) -> Option<u32> {
        None
    }

    pub(in crate::authority) fn combat_mob_status(
        &self,
        _: u64,
        _: u64,
    ) -> Option<(u32, u32, u32, Option<String>)> {
        None
    }

    pub(in crate::authority) fn claim_swing(&mut self, _: mw_session::PlayerId) -> bool {
        false
    }

    pub(in crate::authority) fn take_mob_hits(&mut self) -> Vec<MobHit> {
        Vec::new()
    }

    pub(in crate::authority) fn hostiles_near(
        &self,
        _feet: [f64; 3],
        _radius: f64,
    ) -> Vec<(u64, [i32; 3], f64)> {
        Vec::new()
    }

    pub(in crate::authority) fn blast_mobs(
        &mut self,
        _: &[(u64, u32, [i32; 3], u16)],
    ) -> Result<()> {
        Ok(())
    }

    pub(in crate::authority) fn step_combat(&mut self) -> Result<()> {
        Ok(())
    }

    pub(in crate::authority) fn combat_shield_block(
        &mut self,
        _: mw_session::PlayerId,
        dmg: u32,
        _: Option<[Coord; 3]>,
        _: u64,
    ) -> u32 {
        dmg
    }

    pub(in crate::authority) fn combat_shield_status(
        &self,
        _: mw_session::PlayerId,
        _: u64,
    ) -> Option<String> {
        None
    }

    pub(in crate::authority) fn track_summoned(&mut self, _: &str, _: u64) {}
}

pub(in crate::authority) fn prepare_hulls(
    _: &PackPlan,
    _: &ItemRegistry,
    _: &[String],
) -> Result<Option<std::sync::Arc<crate::authority::block_table::WalkDefs>>> {
    Ok(None)
}

pub(in crate::authority) fn open_with_hulls(
    _: &PackPlan,
    _: &mut dyn StateStore,
    _: (i64, u64),
    _: &crate::authority::wildlife::Wildlife,
    _: (&ItemRegistry, &[String]),
    _: Option<std::sync::Arc<crate::authority::block_table::WalkDefs>>,
    _: Option<std::sync::Arc<mw_world::NameTable>>,
) -> Result<Option<CombatServer>> {
    Ok(None)
}
