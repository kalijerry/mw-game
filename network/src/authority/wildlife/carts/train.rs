//! 动力炉车列推动、矿车集合查询与存档装载辅助。

use super::{CartStore, FURNACE_CART_SPEED};
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::Result;
use mw_coord::Coord;
use mw_items::ItemRegistry;
use mw_mod_actors::ActorsRead;
use mw_save::StateStore;
use mw_transport::{is_cart_kind, CART_FURNACE_KIND};
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;
use std::collections::BTreeSet;
use std::sync::Arc;

impl Wildlife {
    /// 装载本维度的功能矿车扩展状态（保持 `open_with` 既有签名不变）。
    pub(in crate::authority) fn open_carts(
        &mut self,
        store: &mut dyn StateStore,
        items: &Arc<ItemRegistry>,
    ) -> Result<()> {
        self.carts = CartStore::open(store, items)?;
        Ok(())
    }

    pub(super) fn all_live_cart_ids(&self) -> BTreeSet<u64> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter(|r| names.name(r.kind).is_some_and(is_cart_kind))
            .map(|r| r.id)
            .collect()
    }

    pub(super) fn all_carts_in_sim(
        &self,
        sim: Option<&SimRange>,
    ) -> Vec<(u64, String, [Coord; 3])> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter_map(|r| {
                let kind = names.name(r.kind)?;
                if !is_cart_kind(kind) {
                    return None;
                }
                let c = r.pose.chunk();
                if sim.is_some_and(|s| !s.contains(ChunkPos::new(c.x, c.y, c.z))) {
                    return None;
                }
                Some((r.id, kind.to_owned(), r.pose.pos_mm))
            })
            .collect()
    }

    pub(super) fn active_carts_of(
        &self,
        want_kind: &str,
        sim: Option<&SimRange>,
    ) -> Vec<(u64, [Coord; 3])> {
        let names = self.actors.names();
        self.actors
            .book()
            .active()
            .filter(|r| names.name(r.kind) == Some(want_kind))
            .filter(|r| {
                let c = r.pose.chunk();
                sim.is_none_or(|s| s.contains(ChunkPos::new(c.x, c.y, c.z)))
            })
            .map(|r| (r.id, r.pose.pos_mm))
            .collect()
    }
}

impl AuthorityState {
    /// 燃煤中的动力炉矿车推动前方相邻空矿车提速。
    pub(super) fn push_coupled_carts(&mut self, carts: &[(u64, String, [Coord; 3])]) {
        let powered: Vec<(u64, [Coord; 3])> = carts
            .iter()
            .filter(|(id, kind, _)| {
                kind == CART_FURNACE_KIND
                    && self
                        .dim
                        .wildlife
                        .carts
                        .get(*id)
                        .is_some_and(|r| r.fuel_ms > 0)
            })
            .map(|&(id, _, pos)| (id, pos))
            .collect();
        if powered.is_empty() {
            return;
        }
        let max_speed = mw_transport::CartParams::default().max_speed;
        for (loco_id, loco_mm) in powered {
            let Some(loco_w) = self.dim.wildlife.adrift.cart_state(loco_id) else {
                continue;
            };
            let forward = loco_w.vel();
            let flen = forward.length();
            let (dx, dz) = if flen > 0.05 {
                (forward.x / flen, forward.z / flen)
            } else {
                let yaw = loco_w.yaw();
                (yaw.sin(), -yaw.cos())
            };
            for &(other_id, _, other_mm) in carts {
                if other_id == loco_id || self.dim.wildlife.ridden(other_id) {
                    continue;
                }
                let delta = [0, 1, 2].map(|k| (other_mm[k] - loco_mm[k]) as f32 / 1_000.0);
                let dist = (delta[0] * delta[0] + delta[1] * delta[1] + delta[2] * delta[2]).sqrt();
                if !(0.05..=1.5).contains(&dist) {
                    continue;
                }
                let dot = (delta[0] * dx + delta[2] * dz) / dist;
                if dot < 0.25 {
                    continue;
                }
                self.dim
                    .wildlife
                    .adrift
                    .boost_cart(other_id, FURNACE_CART_SPEED, max_speed);
            }
        }
    }
}
