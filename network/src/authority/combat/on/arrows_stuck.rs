//! 插在方块上的箭：有人走近、方块没了或放久了，换成地上的一支箭。

use super::ground::ServerGround;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_combat::host::{arrow_item, Ground};
use mw_runtime::action::ResKey;
use mw_runtime::Coord;

impl AuthorityState {
    /// 插着的箭到时或有人来取，就换成地上的一支箭。
    pub(super) fn release_arrows(&mut self, dt_ms: u64) -> Result<()> {
        if !self.combat.as_ref().is_some_and(|c| c.host.arrows_stuck()) {
            return Ok(());
        }
        let feet: Vec<[_; 3]> = self
            .online_feet()
            .into_iter()
            .filter(|(id, _)| self.route.dims.current(*id).dim == self.route.cur_dim)
            .map(|(_, p)| p.map(|v| (v * 1_000.0) as _))
            .collect();
        let Some(combat) = self.dim.combat.as_mut() else {
            return Ok(());
        };
        let (_, terrain) = self
            .dim
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain unavailable")?;
        let ground = ServerGround {
            terrain,
            flags: &combat.flags,
            hulls: &combat.hulls,
            penalty: 0,
        };
        // 没载入的地方当作还在。
        let solid = |c: [Coord; 3]| ground.cell(c).is_none_or(|cell| cell.solid);
        let gone = combat.host.release_stuck(dt_ms, &solid, &feet);
        for (actor_id, arrow) in gone {
            self.wildlife.despawn(actor_id);
            let item = ResKey::plain(arrow_item(arrow.tier).to_owned());
            if let Some(item) = table_index(self, &item) {
                let at = arrow.shot.pos_mm.map(|v| v.div_euclid(1_000));
                self.land_spoil(at, item, 1)?;
            }
        }
        Ok(())
    }
}
