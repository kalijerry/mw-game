//! 玩家位姿由模拟线程独占。未提交首个合法位置的租约不在任何可见名单内。
mod aboard;
mod adopt;
mod apply;
mod budget;
mod fall;
mod held;
mod lift;
mod logout;
mod motion;
mod path;
mod persist;
mod physics;
mod riding;
#[cfg(test)]
mod stand;
pub(super) mod stats;
mod stuck;
mod transport;
mod way;

use mw_wire::{MotionMode, MoveMeta};
pub(in crate::authority) use persist::{
    load_all as load_saved, save_all as save_saved, SavedPresence,
};
#[cfg(test)]
pub(in crate::authority) use physics::sample_frame;
pub use stats::MoveRejectCounts;
use std::sync::Arc;

use super::{
    hash_ticket, state::AuthorityState, PlayerMove, PlayerPath, PlayerPose, Presence, VisiblePlayer,
};
use anyhow::Result;
pub(in crate::authority) use motion::{chunk as chunk_of, clear, TerrainView};
use motion::{chunk, in_view, Budget};
use mw_session::PlayerId;
use mw_wire::MAX_VISIBLE_PLAYERS;
use std::collections::BTreeMap;
use tokio::sync::oneshot;

pub(crate) const PRESENCE_REQUEST: &[u8; 4] = b"MWV1";
const LEASE_MS: u64 = 3500;
/// 服务端一直忙不过来时，最多替没轮到的玩家多留多久。
const BACKLOG_MS: u64 = 30_000;
/// 仅完成 `fetch_spawn` 预热、尚未建立位姿租约的着陆窗口最长保留时间，超时自动回收。
pub(super) const APPROACH_LEASE_MS: u64 = 15_000;

pub(super) struct Query {
    ticket: [u8; 32],
    scope: crate::dimension::DimScope,
    input: Report,
    reply: oneshot::Sender<Result<(Presence, Option<MoveMeta>)>>,
}

impl Query {
    pub(super) fn respond(self, st: &mut AuthorityState) {
        let res = st
            .in_dim(&self.scope.dim.clone(), |st| match self.input {
                Report::Point(input, meta) => {
                    st.update_presence_ext(&self.ticket, &self.scope, input, meta.as_ref())
                }
                Report::Path(path, meta) => {
                    st.follow_path_ext(&self.ticket, &self.scope, &path, meta.as_ref())
                }
            })
            .and_then(|r| r);
        let _ = self.reply.send(res);
    }
}

/// 客户端报上来的位置：只有一个点，或上次确认以来走过的整段路。
pub(super) enum Report {
    /// 入场、离开，或只报此刻在哪，可附运动元数据。
    Point(PlayerMove, Option<MoveMeta>),
    Path(PlayerPath, Option<MoveMeta>),
}

#[derive(Default)]
pub(super) struct Players(
    BTreeMap<PlayerId, Entry>,
    BTreeMap<PlayerId, u64>,
    pub(super) Arc<stats::RejectCounters>,
    /// `/fly` 与 `/speed` 放宽的移动上限，重新入场时清掉。
    pub(in crate::authority) BTreeMap<PlayerId, mw_cheats::Motion>,
    /// 最近一次把已到的玩家请求全处理完是什么时候；不经队列驱动时为空。
    Option<u64>,
);

struct Entry {
    digest: [u8; 32],
    generation: u64,
    lease: u64,
    last_ms: u64,
    last_input: PlayerMove,
    pose: PlayerPose,
    published: bool,
    budget: Budget,
    told: held::Told,
    walk: path::Walk,
    rel_vel: [f32; 3],
    last_time_ms: u64,
    version: u64,
    mode: MotionMode,
}

impl Players {
    /// 读取累计的移动核对拒绝计数。
    #[cfg(test)]
    pub(in crate::authority) fn reject_counts(&self) -> MoveRejectCounts {
        self.2.snapshot()
    }

    /// 持有位姿租约的玩家。
    pub(in crate::authority) fn ids(&self) -> impl Iterator<Item = PlayerId> + '_ {
        self.0.keys().copied()
    }

    /// 当前持有位姿租约的玩家数量。
    pub(in crate::authority) fn len(&self) -> usize {
        self.0.len()
    }

    /// 玩家是否已建立位姿租约。
    pub(in crate::authority) fn has_lease(&self, id: PlayerId) -> bool {
        self.0.contains_key(&id)
    }

    /// 供受力结算更新在线玩家相对速度与轨迹修订号。
    pub(in crate::authority) fn add_rel_vel(&mut self, id: PlayerId, delta: [f64; 3]) {
        if let Some(entry) = self.0.get_mut(&id) {
            for (v, &dv) in entry.rel_vel.iter_mut().zip(&delta) {
                *v = (*v + dv as f32).clamp(-mw_wire::MAX_REL_SPEED, mw_wire::MAX_REL_SPEED);
            }
            entry.version = entry.version.saturating_add(1);
        }
    }
}

impl AuthorityState {
    /// 仅使用通过服务端校验的脚底位置。未入场、过期或已撤权时不可用于授权。
    pub(super) fn player_position(&self, id: PlayerId) -> Option<[f32; 3]> {
        Some(self.player_feet(id)?.map(|v| v as f32))
    }

    /// 在线玩家的脚底位置，双精度，离原点再远也准。
    pub(super) fn player_feet(&self, id: PlayerId) -> Option<[f64; 3]> {
        self.player_pose(id).map(|p| p.feet)
    }

    /// 仅使用通过服务端校验的完整位姿（含朝向 `yaw` / `pitch`）。
    pub(super) fn player_pose(&self, id: PlayerId) -> Option<PlayerPose> {
        let entry = self.presence.0.get(&id)?;
        (entry.published && self.live(id, entry)).then(|| self.pose_now(id, entry))
    }

    /// 在线且位置已通过校验的玩家与脚底位置，按玩家编号升序。选装玩法包按它找索敌与刷怪的对象。
    #[cfg_attr(not(feature = "combat"), allow(dead_code))]
    pub(super) fn online_positions(&self) -> Vec<(PlayerId, [f32; 3])> {
        let all = self.online_feet().into_iter();
        all.map(|(id, p)| (id, p.map(|v| v as f32))).collect()
    }

    /// 全部在线玩家的脚底位置，双精度。
    pub(super) fn online_feet(&self) -> Vec<(PlayerId, [f64; 3])> {
        self.presence
            .0
            .iter()
            .filter(|(&id, e)| e.published && self.live(id, e))
            .map(|(&id, e)| (id, self.pose_now(id, e).feet))
            .collect()
    }

    /// 已到的玩家请求都处理完了：到此刻还没上报的人，是真的没有上报。
    pub(in crate::authority) fn heard_everyone(&mut self) {
        self.presence.4 = Some(self.started.elapsed().as_millis() as u64);
    }

    /// 判断谁不在了用的时刻。请求排着队时停在上次处理完的时候：
    /// 上报可能早就到了，只是还没轮到，不能算他掉线。
    fn heard_ms(&self) -> u64 {
        let now = self.started.elapsed().as_millis() as u64;
        let floor = now.saturating_sub(BACKLOG_MS);
        self.presence.4.map_or(now, |at| at.max(floor))
    }

    fn live(&self, id: PlayerId, entry: &Entry) -> bool {
        self.heard_ms().saturating_sub(entry.last_ms) < LEASE_MS
            && self.grants.still_visible(
                &entry.digest,
                id,
                entry.generation,
                chunk(self.pose_now(id, entry).feet),
            )
    }

    /// 刷新已在场玩家的租约时间戳；仅在入场前已核验在线的耗时同步指令完成后调用。
    /// 不新建条目，也不绕过 `grants.still_visible` 的撤权校验。
    pub(in crate::authority) fn renew_lease(&mut self, id: PlayerId) {
        let now = self.started.elapsed().as_millis() as u64;
        if let Some(entry) = self.presence.0.get_mut(&id) {
            entry.last_ms = now;
        }
    }

    fn visible(&self, id: PlayerId, ticket: &[u8; 32]) -> Vec<VisiblePlayer> {
        let Some(me) = self.player_feet(id) else {
            return Vec::new();
        };
        // 不同维度的玩家互不可见，同坐标也不会串。
        let here = self.dims.current(id).dim;
        self.presence
            .0
            .iter()
            .filter_map(|(&other, p)| {
                if other == id
                    || !p.published
                    || !self.live(other, p)
                    || self.dims.current(other).dim != here
                {
                    return None;
                }
                let pose = self.pose_now(other, p);
                let target = chunk(pose.feet);
                if !in_view(chunk(me), target) {
                    return None;
                }
                self.grants.authorize(ticket, target)?;
                Some(VisiblePlayer {
                    id: other.0,
                    name: self.grants.shown_name(other),
                    pose,
                })
            })
            .take(MAX_VISIBLE_PLAYERS)
            .collect()
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_aboard;
#[cfg(test)]
mod tests_backlog;
#[cfg(test)]
mod tests_connected;
#[cfg(test)]
mod tests_deck;
#[cfg(test)]
mod tests_far;
#[cfg(test)]
mod tests_frame_accel;
#[cfg(all(test, feature = "combat"))]
mod tests_knockback;
#[cfg(test)]
mod tests_limit;
#[cfg(test)]
mod tests_passive;
#[cfg(test)]
mod tests_path;
#[cfg(test)]
mod tests_physics;
#[cfg(test)]
mod tests_scenarios;
#[cfg(test)]
mod tests_walls;
#[cfg(test)]
mod tests_wiring;

impl AuthorityState {
    /// 传送只改变请求者本人的已验证位姿，未挂载或越界的落点一律拒绝。
    pub(super) fn teleport_player<F: Into<f64>>(
        &mut self,
        id: PlayerId,
        ticket: &[u8; 32],
        feet: [F; 3],
    ) -> bool {
        // 和客户端收到的一致，之后逐位比较才对得上。
        let feet = mw_wire::wire_feet(feet.map(Into::into));
        if self.player_position(id).is_none()
            || !motion::in_world(feet)
            || !clear(self, ticket, feet, feet)
        {
            return false;
        }
        let Some(player) = self.presence.0.get_mut(&id) else {
            return false;
        };
        player.pose.feet = feet;
        player.pose.aboard = None;
        player.budget = player.budget.restart(self.world.now_ms());
        player.rel_vel = [0.0; 3];
        player.mode = MotionMode::Passive;
        player.last_time_ms = self.world.now_ms();
        player.version = player.version.saturating_add(1);
        player.walk.turn_away();
        self.grants.track_position(id, feet);
        self.reconcile_residency();
        true
    }
}
