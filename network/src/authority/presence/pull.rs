//! 一步被拦下时算出“超了多少”，随在场回执告诉客户端；也放限速上限的算法。
use super::stats::RejectReason;
use super::PlayerPose;
use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use mw_wire::{Pull, PullRule};

impl AuthorityState {
    /// 这名玩家此刻的水平限速（格/秒），以及是否按创造身份的飞行上限算。
    pub(super) fn run_limits(&self, id: PlayerId, creative: bool) -> (f32, bool) {
        let creative = creative || self.spectator(id);
        let allowance = self.allowance(id);
        // 饿着肚子跑不快，坐在船、矿车和坐骑上不靠腿。
        let on_foot = !self.wildlife.rides(id.0);
        let starved = on_foot && self.life.diets.sprint_blocked(id.0) && !self.omni_carried(id);
        let boat_cap = self.boat_ice_cap(id).unwrap_or(22.);
        let horiz_cap = if !creative && starved {
            self.hungry_cap(id)
        } else {
            boat_cap
        } * allowance.limit_scale();
        // 开了 `/fly` 或带着万象仪的按创造身份的飞行上限算。
        (
            horiz_cap,
            creative || allowance.fly || self.omni_carried(id),
        )
    }

    /// 玩家正在乘船且船底位于冰道上时，返回对应冰面的权威防回拉速度上限（格/秒）。
    pub(in crate::authority) fn boat_ice_cap(&self, id: PlayerId) -> Option<f32> {
        let ride_id = self.wildlife.ride_of(id.0)?;
        let (kind, pose) = self.wildlife.vehicle(ride_id)?;
        if kind != mw_transport::BOAT_KIND {
            return None;
        }
        let (_, snap) = self
            .world
            .snapshot_of::<crate::authority::TerrainSnapshot>(crate::authority::TERRAIN_ID)?;
        let x = pose.pos_mm[0] as f64 / 1_000.0;
        let y = pose.pos_mm[1] as f64 / 1_000.0 - 0.1;
        let z = pose.pos_mm[2] as f64 / 1_000.0;
        let mut best: Option<f32> = None;
        for (dx, dz) in [
            (0.0, 0.0),
            (0.65, 0.65),
            (0.65, -0.65),
            (-0.65, 0.65),
            (-0.65, -0.65),
        ] {
            let p = mw_world::BlockPos::new(
                (x + dx).floor() as mw_coord::Coord,
                y.floor() as mw_coord::Coord,
                (z + dz).floor() as mw_coord::Coord,
            );
            let Some(chunk) = snap.chunks.get(&p.chunk()) else {
                continue;
            };
            let b = chunk.get(p.local());
            let Some(name) = self.catalog.block_names.get(b.0 as usize) else {
                continue;
            };
            let cap = match name.strip_prefix("base:").unwrap_or(name) {
                "blue_ice" => Some(80.0),
                "pack_ice" => Some(46.0),
                "ice" => Some(28.0),
                _ => None,
            };
            if let Some(c) = cap {
                best = Some(best.map_or(c, |old| old.max(c)));
            }
        }
        best
    }

    /// 从已采纳的位置走到 `to` 被 `reason` 拦下：`ms` 是走到的时刻。
    pub(super) fn explain_pull(
        &self,
        id: PlayerId,
        to: PlayerPose,
        (ms, creative): (u64, bool),
        reason: RejectReason,
    ) -> Option<Pull> {
        let p = self.presence.0.get(&id)?;
        let way: [f32; 3] = std::array::from_fn(|i| (to.feet[i] - p.pose.feet[i]) as f32);
        let mm = |m: f32| (m.max(0.) * 1_000.) as u64;
        let asked = mm(way.iter().map(|v| v * v).sum::<f32>().sqrt());
        let pull = |rule, actual_mm, limit_mm| Pull {
            rule,
            actual_mm,
            limit_mm,
        };
        Some(match reason {
            RejectReason::Collision => pull(PullRule::Blocked, asked, 0),
            RejectReason::Other => pull(PullRule::Invalid, asked, 0),
            RejectReason::Speed => {
                let (cap, creative) = self.run_limits(id, creative);
                match p.budget.excess(ms, way, creative, cap) {
                    Some((actual, limit)) => pull(PullRule::TooFast, mm(actual), mm(limit)),
                    // 额度够，是运动声明本身不合法。
                    None => pull(PullRule::Invalid, asked, 0),
                }
            }
        })
    }
}
