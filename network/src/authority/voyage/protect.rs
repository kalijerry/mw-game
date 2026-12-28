//! 外域防护：每格游戏时间按背包里的部件扣额度，低了提醒和补给，耗尽送回。
//!
//! 部件怎样算、何时提醒在 `mw_voyage::protect`；这里只读玩家位置和背包、提交改动。
//! 返航点和远行舱控制台周围是庇护处，在外域多摆一座控制台就是一处前哨。

use super::super::{handoff::Ledger, state::AuthorityState};
use super::{name_at, travel};
use anyhow::Result;
use mw_coord::Coord;
use mw_journal::Handoff;
use mw_mod_player::{Op, PlayerRead};
use mw_session::{Digest, OpId, PlayerId};
use mw_voyage::capsule::{Ship, BEACON};
use mw_voyage::protect::{self, Event, Gauge};
use mw_worldgen::dimension::DimensionId;
use mw_worldgen::world_region_environments::Place;

/// 庇护处的水平半径。
const SHELTER_REACH: Coord = 6;

/// 脚边有没有返航点或控制台。
fn sheltered(st: &AuthorityState, feet: [f64; 3]) -> bool {
    let at = feet.map(|c| c.floor() as Coord);
    let around = -SHELTER_REACH..=SHELTER_REACH;
    around.clone().any(|dx| {
        around.clone().any(|dz| {
            (-2..=3).any(|dy| {
                name_at(st, [at[0] + dx, at[1] + dy, at[2] + dz])
                    .is_some_and(|n| n == BEACON || Ship::of_console(&n).is_some())
            })
        })
    })
}

impl AuthorityState {
    /// 推进一名玩家的防护额度。不在外域时额度视为已经恢复。
    pub(in crate::authority) fn tick_protection(
        &mut self,
        player: PlayerId,
        dt_ms: u64,
        now: u64,
    ) -> Result<()> {
        let dim = self.route.dims.current(player).dim.clone();
        let ship = Ship::of_dimension(dim.as_str());
        let alive = self.life.vitals.rec(player.0).is_some_and(|r| !r.is_dead());
        let (Some(ship), true) = (ship, alive) else {
            self.story.voyage.gauges.remove(&player.0);
            return Ok(());
        };
        // 位置还没报上来（刚到、刚重连）：这一格不扣，额度留着。
        let Some(feet) = self.player_feet(player) else {
            return Ok(());
        };
        let snap = self.players.snap(player, Some(feet));
        let Some(core) = snap.core(player.0) else {
            return Ok(());
        };
        if core.mode == mw_mod_player::Mode::Creative {
            return Ok(());
        }
        let have = |key: &str| {
            let id = snap.registry().id(key);
            id.is_some_and(|id| core.active().inv.count(id) > 0)
        };
        let suit = protect::suit_from(have);
        let (refill, gauge_item, homing) = (
            have(protect::RECHARGE),
            have(protect::GAUGE),
            have(protect::HOMING),
        );
        let shelter = self.outpost_shelters(dim.as_str(), feet)
            || self.in_dim(&dim, |st| sheltered(st, feet))?;
        let place = if shelter {
            Place::Shelter
        } else {
            Place::Outdoors
        };
        let mut gauge: Gauge = self
            .story
            .voyage
            .gauges
            .get(&player.0)
            .copied()
            .unwrap_or_default();
        let fresh = !self.story.voyage.gauges.contains_key(&player.0);
        let event = gauge.step(&ship.env, &suit, place, dt_ms);
        let secs = protect::stay_secs(&ship.env, &suit, gauge.units());
        if fresh {
            let text = format!("外域环境：按现在的防护，户外约能待 {secs} 秒。返航点旁恢复。");
            self.online.chat.tell(player, text)?;
        }
        if place == Place::Outdoors && refill && gauge.wants_recharge() {
            let used = Op::Take {
                key: mw_runtime::ResKey {
                    item: protect::RECHARGE.into(),
                    data: Vec::new(),
                },
                count: 1,
            };
            let stage = self.players.plan_all(player, vec![used])?;
            let parts: Vec<_> = self.player_part(player, &stage).into_iter().collect();
            let who = (player, OpId(0), now, Digest(0));
            self.log_parts(Ledger::Server, who, Handoff::None, parts, &[])?;
            self.players.commit_player(player, stage, now);
            gauge.recharge(&ship.env, &suit);
            self.online.chat.tell(player, "用掉一个补给包。".into())?;
        } else if let Event::Below(percent) = event {
            if gauge_item {
                let text = format!("防护额度不足 {percent}%，约还能待 {secs} 秒。");
                self.online.chat.tell(player, text)?;
            } else if percent == 25 {
                self.online.chat.tell(player, "防护额度快用完了。".into())?;
            }
        }
        self.story.voyage.gauges.insert(player.0, gauge);
        if event == Event::Recall && gauge.units() == 0 {
            self.recall(player, dim, feet, homing, now)?;
        }
        Ok(())
    }

    /// 额度耗尽：带回舱信号器退到返航点，否则送回本土。背包原样。
    fn recall(
        &mut self,
        player: PlayerId,
        dim: DimensionId,
        feet: [f64; 3],
        homing: bool,
        now: u64,
    ) -> Result<()> {
        let beacon = self.route.dim_spawns.get(&dim).copied().filter(|_| homing);
        if let Some(at) = beacon {
            let land = [at[0] as f64 + 0.5, at[1] as f64 + 1.0, at[2] as f64 + 0.5];
            self.grants.track_position(player, land);
            self.in_dim(&dim, |st| {
                st.place_player(player, land);
                st.reconcile_residency();
            })?;
            self.online
                .chat
                .tell(player, "防护额度耗尽，回舱信号器把你带回了返航点。".into())?;
            return Ok(());
        }
        self.story.voyage.gauges.remove(&player.0);
        let who = (player, OpId(0), now, Digest(0));
        travel(self, who, DimensionId::main(), feet, &[])?;
        self.online
            .chat
            .tell(player, "防护额度耗尽，已把你送回本土。".into())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
