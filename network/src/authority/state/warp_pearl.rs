//! 权威端跃迁珍珠宿主：按维度管理投掷冷却、飞行/静滞加载票、碰撞预备传送与远程召回。
//!
//! 全程只使用整数游戏毫秒（`self.world.now_ms()`），零墙钟、零线程；世界坐标使用 64 位 `Coord`。

mod intent;
mod ops;
#[cfg(test)]
mod tests;
mod view;

pub(in crate::authority) use intent::{run_intent, SYSTEM};

use self::view::{chunk_of_f64, ChunkTerrainView};
use super::AuthorityState;
use crate::authority::block_table::reference;
use crate::authority::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{bail, ensure, Result};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_player::mobility::WARP_PEARL_ITEM_KEY;
use mw_player::pearl::{
    PearlEvent, WarpPearl, PEARL_COOLDOWN_MS, PEARL_FLIGHT_TICKET_MS, PEARL_LOAD_RADIUS_H,
    PEARL_LOAD_RADIUS_V,
};
use mw_runtime::action::{Domain, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockPos, ChunkPos, TicketSource};
use std::collections::BTreeMap;

/// 静滞舱加载票的单次续期窗口（游戏毫秒），剩余不足一半时自动续期。
const STASIS_TICKET_WINDOW_MS: u64 = 60_000;
const STASIS_TICKET_RENEW_BELOW_MS: u64 = 30_000;

struct ActivePearl {
    pearl: WarpPearl,
    ticket_id: Option<u64>,
    ticket_chunk: Option<ChunkPos>,
    ticket_expires_ms: Option<u64>,
    stasis_cell: Option<BlockPos>,
}

struct PendingTeleport {
    owner: PlayerId,
    feet: [f64; 3],
    damage: u32,
}

/// 单个维度独占的跃迁珍珠运行时状态。
#[derive(Default)]
pub(in crate::authority) struct WarpPearlHost {
    next_id: u64,
    last_ms: Option<u64>,
    cooldowns: BTreeMap<u64, u64>,
    pearls: BTreeMap<u64, ActivePearl>,
}

impl WarpPearlHost {
    pub(in crate::authority) fn is_empty(&self) -> bool {
        self.pearls.is_empty()
    }
}

impl AuthorityState {
    /// 权威端投掷一颗跃迁珍珠：校验冷却、扣除库存（创造模式豁免）并签发临时加载票。
    pub(in crate::authority) fn throw_warp_pearl(
        &mut self,
        player: PlayerId,
        origin: [f64; 3],
        dir: [f32; 3],
    ) -> Result<u64> {
        ensure!(
            origin[1].is_finite() && mw_world::in_horizontal_bounds_f64(origin[0], origin[2]),
            "warp pearl origin out of bounds"
        );
        ensure!(
            dir.iter().all(|v| v.is_finite()),
            "warp pearl direction invalid"
        );
        let now_ms = self.world.now_ms();
        if now_ms < self.warp_pearls.ready_at_ms(player) {
            bail!("warp pearl on cooldown");
        }
        if !self.creative(player) {
            let intent = Intent {
                player: player.0,
                expect_rev: None,
                op: Op::Take {
                    key: ResKey::plain(WARP_PEARL_ITEM_KEY),
                    count: 1,
                },
            };
            let checked = PlayerDomain::check(&self.players.state, &intent)
                .map_err(|r| anyhow::anyhow!("warp pearl unavailable: {r:?}"))?;
            let mut stage = PlayerStage::default();
            PlayerDomain::apply(&self.players.state, &mut stage, &checked.plan)
                .map_err(|r| anyhow::anyhow!("warp pearl take failed: {r:?}"))?;
            self.players.commit_player(player, stage, now_ms);
        }
        let next = self.warp_pearls.next_id.wrapping_add(1).max(1);
        self.warp_pearls.next_id = next;
        self.warp_pearls
            .cooldowns
            .insert(player.0, now_ms.saturating_add(PEARL_COOLDOWN_MS));
        let center = chunk_of_f64(origin);
        let expires = now_ms.saturating_add(PEARL_FLIGHT_TICKET_MS);
        let ticket_id = self
            .load_tickets
            .add(
                TicketSource::Internal,
                player.0,
                center,
                PEARL_LOAD_RADIUS_H,
                PEARL_LOAD_RADIUS_V,
                Some(expires),
                now_ms,
            )
            .ok()
            .map(|t| t.id);
        if ticket_id.is_some() {
            self.sync_forced_sim_chunks();
        }
        let pearl = WarpPearl::launch_from(next, player.0, origin, dir);
        self.warp_pearls.pearls.insert(
            next,
            ActivePearl {
                pearl,
                ticket_id,
                ticket_chunk: ticket_id.map(|_| center),
                ticket_expires_ms: ticket_id.map(|_| expires),
                stasis_cell: None,
            },
        );
        Ok(next)
    }

    /// 每模拟刻推进当前维度全部跃迁珍珠，并在命中或静滞触发时先备妥碰撞再传送。
    pub(in crate::authority) fn step_warp_pearls(&mut self) -> Result<()> {
        let now_ms = self.world.now_ms();
        let prev_ms = self.warp_pearls.last_ms.replace(now_ms).unwrap_or(now_ms);
        let dt_ms = now_ms.saturating_sub(prev_ms);
        if dt_ms == 0 || self.warp_pearls.pearls.is_empty() {
            return Ok(());
        }
        let Ok(reg) = reference() else {
            return Ok(());
        };
        let Some((_, snap)) = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
            return Ok(());
        };
        let view = ChunkTerrainView {
            chunks: &snap.chunks,
            names: &self.catalog.block_names,
            reg,
        };
        let mut finished = Vec::new();
        let mut teleports = Vec::new();
        let mut ticket_ops = Vec::new();
        for (&id, active) in &mut self.dim.warp_pearls.pearls {
            match active.pearl.step_ms(&view, dt_ms) {
                PearlEvent::EnteredStasis { cell } => {
                    let bp = BlockPos::new(cell.x, cell.y, cell.z);
                    active.stasis_cell = Some(bp);
                    ticket_ops.push((id, bp.chunk(), STASIS_TICKET_WINDOW_MS));
                }
                PearlEvent::Teleport {
                    owner,
                    feet,
                    damage,
                    ..
                } => {
                    teleports.push(PendingTeleport {
                        owner: PlayerId(owner),
                        feet: [feet.x, feet.y, feet.z],
                        damage,
                    });
                    finished.push(id);
                }
                PearlEvent::Expired => finished.push(id),
                PearlEvent::None => {
                    let p = active.pearl.pos;
                    let cur_chunk = chunk_of_f64([p.x, p.y, p.z]);
                    let renew = if active.pearl.is_stasis() {
                        let left = active
                            .ticket_expires_ms
                            .map_or(0, |exp| exp.saturating_sub(now_ms));
                        (active.ticket_chunk != Some(cur_chunk)
                            || left < STASIS_TICKET_RENEW_BELOW_MS)
                            .then_some(STASIS_TICKET_WINDOW_MS)
                    } else {
                        (active.ticket_chunk != Some(cur_chunk)).then_some(PEARL_FLIGHT_TICKET_MS)
                    };
                    if let Some(ttl) = renew {
                        ticket_ops.push((id, cur_chunk, ttl));
                    }
                }
            }
        }
        self.apply_pearl_ticket_ops(ticket_ops, now_ms);
        self.remove_pearls(&finished);
        for tp in teleports {
            self.finish_pearl_teleport(tp, now_ms);
        }
        Ok(())
    }
}
