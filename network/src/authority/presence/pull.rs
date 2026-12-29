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
        let horiz_cap = if !creative && starved {
            self.hungry_cap(id)
        } else {
            22.
        } * allowance.limit_scale();
        // 开了 `/fly` 或带着万象仪的按创造身份的飞行上限算。
        (
            horiz_cap,
            creative || allowance.fly || self.omni_carried(id),
        )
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
