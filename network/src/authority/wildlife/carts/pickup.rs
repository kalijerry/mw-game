//! 漏斗矿车高速吸物：每 [`super::HOPPER_CART_PICKUP_MS`] 扫描车格及正上方整格实心方块顶部，
//! 穿透实心块将掉落物原子转移进 5 格矿车容器；空间不足时保留余量，绝不复制或吞物。

use super::HOPPER_CART_PICKUP_MS;
use crate::authority::act_views::{stack_of, DropsSnap};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::writers;
use anyhow::{anyhow, Result};
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_containers::Chest;
use mw_mod_drops::{DropsDomain, DropsSnapshot, DropsStage, Plan, DROPS_ID};
use mw_runtime::action::{Domain, Stage};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_transport::CART_HOPPER_KIND;
use mw_world::sim_range::SimRange;
use mw_world::ChunkPos;

impl AuthorityState {
    /// 推进本维度所有未锁定且处于活跃模拟区内的漏斗矿车吸物。
    pub(super) fn step_hopper_cart_pickup(
        &mut self,
        now_ms: u64,
        sim: Option<&SimRange>,
    ) -> Result<()> {
        let slot = now_ms / HOPPER_CART_PICKUP_MS;
        if self.dim.wildlife.carts.pickup_slot == Some(slot) {
            return Ok(());
        }
        self.dim.wildlife.carts.pickup_slot = Some(slot);
        let items = self.dim.chests.items().clone();
        let hoppers: Vec<(u64, [Coord; 3])> = self
            .dim
            .wildlife
            .active_carts_of(CART_HOPPER_KIND, sim)
            .into_iter()
            .filter(|(id, _)| self.dim.wildlife.carts.get(*id).is_none_or(|r| !r.locked))
            .collect();
        if hoppers.is_empty() {
            return Ok(());
        }
        let dim = self.route.cur_dim.as_str().to_owned();
        for (cart_id, pos_mm) in hoppers {
            let Some((rev, snap)) = self.dim.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
                break;
            };
            if snap.drops.is_empty() {
                break;
            }
            let cell = pos_mm.map(|v| v.div_euclid(1_000));
            let c = ChunkPos::new(
                cell[0].div_euclid(16),
                cell[1].div_euclid(16),
                cell[2].div_euclid(16),
            );
            if sim.is_some_and(|s| !s.contains(c)) {
                continue;
            }
            let Some(rec) = self
                .dim
                .wildlife
                .carts
                .ensure(cart_id, CART_HOPPER_KIND, &items)
            else {
                continue;
            };
            let Some(mut draft) = rec.container.clone() else {
                continue;
            };
            let mut stage = DropsStage::default();
            let (cx, cy, cz) = (cell[0] as f64, cell[1] as f64, cell[2] as f64);
            let mut took_any = false;
            for drop in &snap.drops {
                let loc = snap.location_of(drop.id);
                if loc.dim != dim || loc.space.is_some() {
                    continue;
                }
                // 穿透正上方整格实心方块（y+1..y+2）与车格自身吸取掉落物。
                let [dx, dy, dz] = drop.pos;
                if dx < cx - 0.15
                    || dx > cx + 1.15
                    || dz < cz - 0.15
                    || dz > cz + 1.15
                    || dy < cy - 0.1
                    || dy > cy + 2.0
                {
                    continue;
                }
                let Some(pile) = stack_of(drop, &self.catalog.items, &items) else {
                    continue;
                };
                let Some(item_id) = items.id(&pile.key.item) else {
                    continue;
                };
                if !pile.key.data.is_empty() {
                    continue;
                }
                let stack = mw_items::ItemStack::new(item_id, pile.count);
                let took = draft.give(stack);
                if took == 0 {
                    continue;
                }
                let drops_view = DropsSnap::new(Some(pile.clone()), rev);
                let plan = Plan::Take {
                    id: drop.id,
                    key: pile.key,
                    count: took,
                };
                if DropsDomain::apply(&drops_view, &mut stage, &plan).is_err() {
                    // 理论上不会失败；一旦拒绝立刻回滚草稿，保证守恒。
                    draft = take_back(&draft, item_id, took);
                    continue;
                }
                took_any = true;
            }
            if !took_any || Stage::is_empty(&stage) {
                continue;
            }
            let payload = stage.encode();
            let op = rev + 1;
            let who = (PlayerId(writers::CARTS), OpId(op), now_ms, Digest(0));
            let part = self.world_part(DROPS_ID, (writers::CARTS, op), &payload);
            let logged = self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
            if let Err(e) = self.dim.world.submit(RawCmd {
                target: DROPS_ID.into(),
                player: writers::CARTS,
                op,
                expected_revision: rev,
                payload,
            }) {
                self.void_logged(logged, who.0, who.1, now_ms);
                return Err(anyhow!("hopper cart pickup submit failed: {e:?}"));
            }
            if let Some(rec) = self.dim.wildlife.carts.records.get_mut(&cart_id) {
                rec.container = Some(draft);
                self.dim.wildlife.carts.rev = self.dim.wildlife.carts.rev.wrapping_add(1);
            }
        }
        Ok(())
    }
}

fn take_back(chest: &Chest, item_id: mw_items::ItemId, count: u32) -> Chest {
    let mut out = chest.clone();
    let _ = out.take(count, &|id| id == item_id.0);
    out
}
