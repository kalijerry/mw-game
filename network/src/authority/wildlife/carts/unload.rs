//! 容器矿车自动卸货：当运输箱矿车或漏斗矿车停在/经过静止漏斗正上方时，
//! 每 [`HOPPER_PERIOD_MS`] 向未锁定、有空位的漏斗原子转移 1 件物品，严格守恒不吞物。

use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::writers;
use anyhow::Result;
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_containers::hopper::{room, Port, HOPPER_BLOCKS, HOPPER_PERIOD_MS};
use mw_mod_containers::{ContainersStage, Write};
use mw_session::{Digest, OpId, PlayerId};
use mw_transport::{CART_CHEST_KIND, CART_HOPPER_KIND};
use mw_world::sim_range::SimRange;

impl AuthorityState {
    /// 推进本维度活跃区内容器矿车向正下方漏斗卸货。
    pub(super) fn step_cart_unload(&mut self, now_ms: u64, sim: Option<&SimRange>) -> Result<()> {
        let slot = now_ms / HOPPER_PERIOD_MS;
        if self.dim.wildlife.carts.unload_slot == Some(slot) {
            return Ok(());
        }
        self.dim.wildlife.carts.unload_slot = Some(slot);
        let mut carts = self.dim.wildlife.active_carts_of(CART_CHEST_KIND, sim);
        carts.extend(self.dim.wildlife.active_carts_of(CART_HOPPER_KIND, sim));
        if carts.is_empty() {
            return Ok(());
        }
        carts.sort_unstable_by_key(|&(id, _)| id);
        let items = self.dim.chests.items().clone();
        for (cart_id, pos_mm) in carts {
            let Some(rec) = self.dim.wildlife.carts.records.get(&cart_id) else {
                continue;
            };
            if rec.locked {
                continue;
            }
            let cell = pos_mm.map(|v| v.div_euclid(1_000));
            let below: [Coord; 3] = [cell[0], cell[1].saturating_sub(1), cell[2]];
            let is_hopper =
                self.block_names_near()?(below).is_some_and(|name| HOPPER_BLOCKS.contains(&name));
            if !is_hopper {
                continue;
            }
            // 漏斗本身被信号锁住时不抽矿车。
            if self.dim.circuit.level(below) > 0 {
                continue;
            }
            let Some(hopper_chest) = self.dim.chests.containers.get(below) else {
                continue;
            };
            let mut target_slots = hopper_chest.slots().to_vec();
            let Some(cart_chest) = rec.container.as_ref() else {
                continue;
            };
            let mut moved_slot: Option<(usize, usize)> = None;
            for (i, slot) in cart_chest.slots().iter().enumerate() {
                let Some(stack) = slot else { continue };
                let one = stack.with_count(1);
                if let Some(j) = room(&target_slots, Port::Store, true, &one, &items) {
                    moved_slot = Some((i, j));
                    break;
                }
            }
            let Some((from_i, to_j)) = moved_slot else {
                continue;
            };
            let mut next_cart = cart_chest.clone();
            let Some(stack) = next_cart.slots()[from_i] else {
                continue;
            };
            let one = stack.with_count(1);
            let next_src = (stack.count > 1).then(|| stack.with_count(stack.count - 1));
            let _ = next_cart.set_slot(from_i, next_src);
            let next_cnt = target_slots[to_j].map_or(1, |s| s.count + 1);
            target_slots[to_j] = Some(one.with_count(next_cnt));
            let image = target_slots
                .iter()
                .map(|s| s.map(|s| (hopper_chest.key_of(&s), s.count)))
                .collect();
            let mut stage = ContainersStage::default();
            stage.put(below, Write::Image(image));
            let Some(part) = self.chest_part(&stage) else {
                continue;
            };
            let op = self.dim.chests.rev() + 1;
            let who = (PlayerId(writers::CARTS), OpId(op), now_ms, Digest(0));
            let _ = self.log_parts(Ledger::Server, who, Handoff::None, vec![part], &[])?;
            self.dim.chests.commit(stage, now_ms);
            if let Some(rec) = self.dim.wildlife.carts.records.get_mut(&cart_id) {
                rec.container = Some(next_cart);
                self.dim.wildlife.carts.rev = self.dim.wildlife.carts.rev.wrapping_add(1);
            }
        }
        Ok(())
    }
}
