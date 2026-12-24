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
