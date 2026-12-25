//! 从 `combat` 拆出：`gameplay_pack_combat_pack`。

use super::*;
use crate::pack::ActorTypeReg;
use crate::packs::combat_data::{actor_regs, COMBAT_PACK_ID};
use crate::packs::combat_look::{
    elite_target, look_lines, shield_status, trial_hud, victory_summary,
};
use mw_items::{Catalog, DataError, ItemRegistry};
use mw_world::World;

impl GameplayPack for CombatPack {
    fn id(&self) -> &'static str {
        COMBAT_PACK_ID
    }

    fn manifest(&self) -> Option<mw_runtime::PackManifest> {
        Some(crate::pack_manifest::COMBAT_MANIFEST)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        crate::packs::registered::content(mw_mod_combat::MANIFEST.id).append_items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        actor_regs()
    }

    fn actor_down(&self, actor_id: u64, now_ms: u64) -> bool {
        self.host
            .as_ref()
            .and_then(|h| h.view().later.hounds.get(&actor_id))
            .is_some_and(|hound| hound.is_down(now_ms))
    }

    fn look_actor(
        &self,
        actor_id: u64,
        kind_name: &str,
        _w: &World,
        _i: &ItemRegistry,
    ) -> Vec<crate::look_extra::LookLine> {
        look_lines(self.host.as_ref(), actor_id, kind_name)
    }

    fn combat_elite_target(&self, id: u64, k: &str) -> Option<crate::combat_hud::EliteTargetView> {
        elite_target(self.host.as_ref(), id, k)
    }

    fn combat_shield_status(&self, player: u64, now_ms: u64) -> Option<(u32, u32, bool, bool)> {
        shield_status(self.host.as_ref(), player, now_ms)
    }

    fn combat_trial_hud(&self, now_ms: u64) -> Option<crate::combat_hud::TrialHudPhase> {
        trial_hud(self.host.as_ref(), now_ms)
    }

    fn combat_victory_summary(&self) -> Option<crate::combat_hud::CombatVictorySummary> {
        victory_summary(self.host.as_ref())
    }
}
