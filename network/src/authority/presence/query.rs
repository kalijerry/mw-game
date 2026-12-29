//! 玩家位姿请求封装：在模拟线程上分派单点位姿与逐步路径上报。
use super::AuthorityState;
use super::{PlayerMove, PlayerPath, Presence};
use crate::dimension::DimScope;
use anyhow::Result;
use mw_wire::{DigMark, MoveMeta};
use tokio::sync::oneshot;

pub(in crate::authority) struct Query {
    pub(in crate::authority::presence) ticket: [u8; 32],
    pub(in crate::authority::presence) scope: DimScope,
    pub(in crate::authority::presence) input: Report,
    pub(in crate::authority::presence) reply: oneshot::Sender<Result<(Presence, Option<MoveMeta>)>>,
}

impl Query {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let res = st.in_dim(&self.scope.dim.clone(), |st| match self.input {
            Report::Point(i, m) => st.update_presence_ext(&self.ticket, &self.scope, i, m.as_ref()),
            Report::Path(p, m, d) => {
                st.follow_path_with_dig(&self.ticket, &self.scope, &p, m.as_ref(), d)
            }
        });
        let _ = self.reply.send(res.and_then(|r| r));
    }
}

/// 客户端报上来的位置：只有一个点，或上次确认以来走过的整段路。
pub(in crate::authority::presence) enum Report {
    Point(PlayerMove, Option<MoveMeta>),
    Path(PlayerPath, Option<MoveMeta>, Option<Option<DigMark>>),
}

impl super::Players {
    /// 读取累计的移动核对拒绝计数。
    #[cfg(test)]
    pub(in crate::authority) fn reject_counts(&self) -> super::MoveRejectCounts {
        self.2.snapshot()
    }

    /// 持有位姿租约的玩家。
    pub(in crate::authority) fn ids(&self) -> impl Iterator<Item = mw_session::PlayerId> + '_ {
        self.0.keys().copied()
    }

    /// 当前持有位姿租约的玩家数量。
    pub(in crate::authority) fn len(&self) -> usize {
        self.0.len()
    }

    /// 玩家是否已建立位姿租约。
    pub(in crate::authority) fn has_lease(&self, id: mw_session::PlayerId) -> bool {
        self.0.contains_key(&id)
    }

    /// 供受力结算更新在线玩家相对速度与轨迹修订号。
    pub(in crate::authority) fn add_rel_vel(&mut self, id: mw_session::PlayerId, delta: [f64; 3]) {
        if let Some(entry) = self.0.get_mut(&id) {
            for (v, &dv) in entry.rel_vel.iter_mut().zip(&delta) {
                *v = (*v + dv as f32).clamp(-mw_wire::MAX_REL_SPEED, mw_wire::MAX_REL_SPEED);
            }
            entry.version = entry.version.saturating_add(1);
        }
    }
}
