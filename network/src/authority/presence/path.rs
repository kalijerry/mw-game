//! 逐步核对玩家走过的路。
//!
//! 客户端每帧重发全部没确认的步子，这里按编号跳过已采纳的，其余一步一步查限速和碰撞。
//! 某一步不能走时停在它前面，校正号加一：带旧校正号的路都是从错的地方走出来的，一律不看，
//! 直到客户端退回来重新走，免得同一个错误把人连拉几次。
use super::motion::{clear, Budget};
use super::{aboard, chunk, lift, Entry, PlayerPath, PlayerPose, Presence};
use crate::authority::state::AuthorityState;
use crate::dimension::DimScope;
use anyhow::{ensure, Context, Result};
use mw_session::PlayerId;
use mw_wire::PathStep;

/// 客户端有挖放还没结果时，走不过去的一步最多等多久才判为走错，毫秒。
const SETTLE_MS: u64 = 3000;

/// 一名玩家的路核对到哪了。
#[derive(Default)]
pub(super) struct Walk {
    /// 收到第一段路时跟客户端对上，之后由服务端递增。
    turn: Option<u32>,
    /// 最后采纳的步子。
    settled: u64,
    /// 从什么时候起在等客户端的挖放落定。
    waiting: Option<u64>,
}

impl Walk {
    pub(super) fn turn(&self) -> u32 {
        self.turn.unwrap_or_default()
    }

    /// 位置被改到别处：在途的路全部作废。
    pub(super) fn turn_away(&mut self) {
        self.turn = self.turn.map(|t| t.wrapping_add(1));
        self.waiting = None;
    }
}

impl AuthorityState {
    pub(super) fn follow_path(
        &mut self,
        ticket: &[u8; 32],
        scope: &DimScope,
        path: &PlayerPath,
    ) -> Result<Presence> {
        self.expire_players();
        let (id, generation) = self
            .grants
            .authorize_any(ticket)
            .context("presence access denied")?;
        self.dims
            .admit(id, scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let digest = super::hash_ticket(ticket);
        let now = self.started.elapsed().as_millis() as u64;
        let p = self.presence.0.get_mut(&id).context("expired presence")?;
        ensure!(
            p.lease == path.lease && p.generation == generation && p.digest == digest,
            "stale lease"
        );
        p.last_ms = now;
        let turn = *p.walk.turn.get_or_insert(path.turn);
        if turn == path.turn && self.walk_steps(id, ticket, path, now) {
            self.settle_in(id, now);
        }
        let players = self.visible(id, ticket);
        let p = &self.presence.0[&id];
        Ok(Presence {
            lease: path.lease,
            sequence: p.walk.settled,
            turn: p.walk.turn(),
            pose: self.pose_now(id, p),
            held: self.held_news(id, &players),
            players,
        })
    }

    /// 走到不能走为止，返回有没有采纳至少一步。没有新步子也算站在原处。
    fn walk_steps(&mut self, id: PlayerId, ticket: &[u8; 32], path: &PlayerPath, now: u64) -> bool {
        let creative = self.creative(id);
        let ms = self.world.now_ms();
        let settled = self.presence.0[&id].walk.settled;
        let mut moved = self.presence.0[&id].published;
        for step in path.steps.iter().filter(|s| s.sequence > settled) {
            // 步子按走到它的时刻算限速。整段路花的时间不会超过服务端自己等的时间。
            // 也不早于上一步，免得同一段时间算两遍。
            let spent = self.presence.0[&id].budget.spent_until();
            let at = ms.saturating_sub(step.age_ms.into()).max(spent);
            let accepted = self.try_step(id, ticket, step, (at, creative));
            let Some(p) = self.presence.0.get_mut(&id) else {
                return false;
            };
            let Some((pose, budget)) = accepted else {
                let since = *p.walk.waiting.get_or_insert(now);
                if !path.unsettled || now.saturating_sub(since) >= SETTLE_MS {
                    p.walk.turn_away();
                }
                break;
            };
            p.walk.settled = step.sequence;
            p.walk.waiting = None;
            self.adopt(id, pose, budget);
            moved = true;
        }
        moved
    }

    /// 走不通时补载缺的区块再试一次：客户端已经有的区块，服务端可能刚卸掉。
    fn try_step(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        step: &PathStep,
        when: (u64, bool),
    ) -> Option<(PlayerPose, Budget)> {
        let p = &self.presence.0[&id];
        let first = self.judge(ticket, p, step.pose, when);
        if first.is_some() {
            return first;
        }
        let ends = [p.pose.feet, step.pose.feet];
        let mut loaded = false;
        for [x, y, z] in ends {
            for (dx, dy, dz) in [-0.3, 0.3].into_iter().flat_map(|dx| {
                [0., 1.8]
                    .into_iter()
                    .flat_map(move |dy| [-0.3, 0.3].map(|dz| (dx, dy, dz)))
            }) {
                let at = chunk([x + dx, y + dy, z + dz]);
                if !self.is_resident(at) && self.grants.authorize(ticket, at).is_some() {
                    loaded |= self.ensure_resident(at).is_ok();
                }
            }
        }
        let p = &self.presence.0[&id];
        loaded.then(|| self.judge(ticket, p, step.pose, when))?
    }

    /// 从已采纳的位置走到 `proposed` 行不行，`when` 是走到的时刻和是不是创造身份。
    pub(super) fn judge(
        &self,
        ticket: &[u8; 32],
        p: &Entry,
        proposed: PlayerPose,
        (ms, creative): (u64, bool),
    ) -> Option<(PlayerPose, Budget)> {
        if p.pose.aboard.is_some() || proposed.aboard.is_some() {
            return aboard::step(self, ticket, (&p.pose, &p.budget), proposed, (ms, creative));
        }
        let (from, to) = (p.pose.feet, proposed.feet);
        p.budget
            .consume(ms, from, to, creative)
            .filter(|_| clear(self, ticket, from, to))
            .filter(|_| aboard::beside(self, ticket, from, to, ms))
            .or_else(|| {
                // 升降台穿层：不沿途查碰撞，只核对两端与落点。
                let hop =
                    lift::lift_hop(self, from, to, proposed.lift) && clear(self, ticket, to, to);
                hop.then(|| p.budget.restart(ms))
            })
            .map(|budget| (proposed, budget))
    }

    /// 身份取服务端的记录。
    pub(super) fn creative(&self, id: PlayerId) -> bool {
        self.players
            .state
            .core(id.0)
            .is_some_and(|c| c.mode == mw_mod_player::Mode::Creative)
    }

    /// 采纳一步。
    pub(super) fn adopt(&mut self, id: PlayerId, mut pose: PlayerPose, budget: Budget) {
        // 方向只用于核对本次移动，不留在位姿里转发给别人。
        pose.lift = None;
        if let Some(p) = self.presence.0.get_mut(&id) {
            (p.pose, p.budget, p.published) = (pose, budget, true);
        }
        self.grants.track_position(id, pose.feet);
    }

    /// 一次上报核对完，按最后的位置更新其余状态。
    pub(super) fn settle_in(&mut self, id: PlayerId, now: u64) {
        let feet = self.presence.0[&id].pose.feet;
        self.active_players.insert(id, now);
        self.drag_vehicle(id, feet);
    }
}
