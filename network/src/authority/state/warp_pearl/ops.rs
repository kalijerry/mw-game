//! 跃迁珍珠加载票续期、回收与静滞舱远程召回。

use super::view::chunk_of_f64;
use super::{AuthorityState, PendingTeleport, WarpPearlHost};
use crate::authority::presence::{arrive, body_chunks};
use anyhow::Result;
use mw_coord::Coord;
use mw_mod_vitals::DamageSource;
use mw_player::pearl::{
    PearlEvent, PearlState, PEARL_FLIGHT_TICKET_MS, PEARL_LOAD_RADIUS_H, PEARL_LOAD_RADIUS_V,
};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, TicketSource};

impl AuthorityState {
    /// 远程一键召回：触发指定格或其正下方柱内的静滞珍珠（如活板门闭合信号联动）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn recall_stasis_pearls_at(
        &mut self,
        trigger: BlockPos,
    ) -> Result<usize> {
        let now_ms = self.world.now_ms();
        let mut hit = Vec::new();
        let mut teleports = Vec::new();
        for (&id, active) in &mut self.warp_pearls.pearls {
            let PearlState::Stasis {
                column_cell,
                water_top_y,
                ..
            } = active.pearl.state
            else {
                continue;
            };
            let top = BlockPos::new(column_cell.x, column_cell.y, column_cell.z);
            let lid_y = (water_top_y + 0.08).floor() as Coord;
            let matches =
                trigger == top || (trigger.x == top.x && trigger.z == top.z && trigger.y == lid_y);
            if matches {
                if let PearlEvent::Teleport {
                    owner,
                    feet,
                    damage,
                    ..
                } = active.pearl.force_trigger()
                {
                    teleports.push(PendingTeleport {
                        owner: PlayerId(owner),
                        feet: [feet.x, feet.y, feet.z],
                        damage,
                    });
                    hit.push(id);
                }
            }
        }
        self.remove_pearls(&hit);
        for tp in teleports {
            self.finish_pearl_teleport(tp, now_ms);
        }
        Ok(hit.len())
    }

    pub(super) fn remove_pearls(&mut self, ids: &[u64]) {
        for id in ids {
            if let Some(removed) = self.warp_pearls.pearls.remove(id) {
                if let Some(tid) = removed.ticket_id {
                    let _ = self.load_tickets.remove(tid);
                }
            }
        }
        self.sync_forced_sim_chunks();
    }

    pub(super) fn apply_pearl_ticket_ops(&mut self, ops: Vec<(u64, ChunkPos, u64)>, now_ms: u64) {
        for (id, center, ttl_ms) in ops {
            let Some((owner, old)) = self
                .warp_pearls
                .pearls
                .get_mut(&id)
                .map(|a| (a.pearl.owner, a.ticket_id.take()))
            else {
                continue;
            };
            if let Some(old_id) = old {
                let _ = self.load_tickets.remove(old_id);
            }
            let expires = now_ms.saturating_add(ttl_ms);
            let added = self
                .load_tickets
                .add(
                    TicketSource::Internal,
                    owner,
                    center,
                    PEARL_LOAD_RADIUS_H,
                    PEARL_LOAD_RADIUS_V,
                    Some(expires),
                    now_ms,
                )
                .ok()
                .map(|t| t.id);
            if let Some(active) = self.warp_pearls.pearls.get_mut(&id) {
                active.ticket_id = added;
                active.ticket_chunk = added.map(|_| center);
                active.ticket_expires_ms = added.map(|_| expires);
            }
        }
    }

    pub(super) fn finish_pearl_teleport(&mut self, tp: PendingTeleport, now_ms: u64) {
        let _ = self.load_tickets.add(
            TicketSource::Internal,
            tp.owner.0,
            chunk_of_f64(tp.feet),
            PEARL_LOAD_RADIUS_H,
            PEARL_LOAD_RADIUS_V,
            Some(now_ms.saturating_add(PEARL_FLIGHT_TICKET_MS)),
            now_ms,
        );
        self.sync_forced_sim_chunks();
        for chunk in body_chunks(tp.feet) {
            let _ = self.ensure_resident(chunk);
        }
        if arrive(self, tp.owner, tp.feet).is_ok() && tp.damage > 0 && !self.mode_flight(tp.owner) {
            let _ = self.hurt(tp.owner, tp.damage, DamageSource::Other);
        }
    }
}

impl WarpPearlHost {
    /// 当前存活（飞行中或静滞悬浮）的跃迁珍珠数量。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn active_count(&self) -> usize {
        self.pearls.len()
    }

    /// 指定编号的珍珠是否处于静滞悬浮态。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn is_stasis(&self, id: u64) -> bool {
        self.pearls.get(&id).is_some_and(|p| p.pearl.is_stasis())
    }

    /// 指定编号的珍珠当前持有的内部加载票编号。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn ticket_of(&self, id: u64) -> Option<u64> {
        self.pearls.get(&id).and_then(|p| p.ticket_id)
    }

    /// 玩家下一次允许投掷跃迁珍珠的游戏毫秒时刻。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn ready_at_ms(&self, player: PlayerId) -> u64 {
        self.cooldowns.get(&player.0).copied().unwrap_or(0)
    }
}
