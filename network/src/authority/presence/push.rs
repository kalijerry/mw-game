//! 远端玩家位姿主动推送（`MWV2`）：订阅者保持一条长流，仅在其他可见玩家位姿变化时下发。
//!
//! 静止时不发任何帧（零增量流量）；若流断开或暂不可用，客户端自动退回原有的 `MWV1` 心跳轮询。
//! 复用 `mw_wire::Presence` 编解码，不改变方块与区块下发协议。
use super::AuthorityState;
use crate::{
    authority::{dispatch::SimRequest, AuthorityService, LiveClient, Presence, VisiblePlayer},
    dimension::DimScope,
    session::PlayerPushStream,
    Mode,
};
use anyhow::{Context, Result};
use mw_session::PlayerId;
use std::{collections::BTreeMap, sync::Arc};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::{oneshot, watch},
};

pub(crate) const PRESENCE_PUSH_REQUEST: &[u8; 4] = b"MWV2";
/// 单条推送帧上限，与 `MWV1` 回复保持一致。
pub(crate) const MAX_PUSH_FRAME: usize = 32 * 1024;

/// 服务端推送通道的读取端；递增序号保证每次变更都会唤醒发送任务。
pub(crate) type PushReceiver = watch::Receiver<(u64, Option<Arc<[u8]>>)>;
type PushSender = watch::Sender<(u64, Option<Arc<[u8]>>)>;

struct PushSub {
    ticket: [u8; 32],
    scope: DimScope,
    seq: u64,
    tx: PushSender,
    last_players: Vec<VisiblePlayer>,
    last_dig: mw_wire::DigList,
    last_locator: mw_wire::LocatorState,
    last_wardrobe: Vec<mw_wire::WardrobeEvent>,
}

/// 在线订阅者表；每位玩家同时只保留最新一条推送流。
#[derive(Default)]
pub(super) struct PushHost(BTreeMap<PlayerId, PushSub>);

impl PushHost {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn remove(&mut self, id: PlayerId) {
        self.0.remove(&id);
    }

    fn insert(&mut self, id: PlayerId, sub: PushSub) {
        self.0.retain(|_, s| !s.tx.is_closed());
        self.0.insert(id, sub);
    }
}

/// 模拟线程处理的订阅请求。
pub(crate) struct Subscribe {
    ticket: [u8; 32],
    scope: DimScope,
    reply: oneshot::Sender<Result<PushReceiver>>,
}

impl Subscribe {
    pub(in crate::authority) fn respond(self, st: &mut AuthorityState) {
        let res = st.subscribe_players(self.ticket, self.scope);
        let _ = self.reply.send(res);
    }
}

fn seal_push(
    lease: u64,
    own: mw_wire::PlayerPose,
    players: Vec<VisiblePlayer>,
    dig: Option<mw_wire::DigList>,
    locator: Option<mw_wire::LocatorState>,
    wardrobe: Option<mw_wire::WardrobeSnapshot>,
) -> Option<Arc<[u8]>> {
    let frame = Presence {
        lease: lease.max(1),
        sequence: 0,
        turn: 0,
        pose: own,
        players,
        held: None,
        armor: None,
        why: None,
        dig,
        locator,
        wardrobe,
    }
    .seal()
    .ok()?;
    (frame.len() <= MAX_PUSH_FRAME).then(|| Arc::<[u8]>::from(frame))
}

impl AuthorityState {
    pub(super) fn subscribe_players(
        &mut self,
        ticket: [u8; 32],
        scope: DimScope,
    ) -> Result<PushReceiver> {
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("presence push access denied")?;
        self.route
            .dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let dim = scope.dim.clone();
        let (lease, own, players, dig, locator, wardrobe) = self.in_dim(&dim, |st| {
            let lease = st.presence.0.get(&player).map_or(1, |e| e.lease.max(1));
            let own = st.player_pose(player).unwrap_or_default();
            let players = st.visible(player, &ticket);
            let dig = st.dig_list(&ticket, &players);
            let locator = st.locator_state(&players);
            let wardrobe = st.wardrobe_entries(&players);
            (lease, own, players, dig, locator, wardrobe)
        })?;
        let loc_changed = locator != mw_wire::LocatorState::default();
        let (initial, seq) =
            if players.is_empty() && dig.is_empty() && !loc_changed && wardrobe.is_empty() {
                (None, 0)
            } else {
                let dig_opt = (!dig.is_empty()).then(|| dig.clone());
                let loc_opt = loc_changed.then(|| locator.clone());
                let ward_opt = (!wardrobe.is_empty()).then(|| mw_wire::WardrobeSnapshot {
                    full: true,
                    entries: wardrobe.clone(),
                });
                (
                    seal_push(lease, own, players.clone(), dig_opt, loc_opt, ward_opt),
                    1,
                )
            };
        let (tx, rx) = watch::channel((seq, initial));
        self.presence.5.insert(
            player,
            PushSub {
                ticket,
                scope,
                seq,
                tx,
                last_players: players,
                last_dig: dig,
                last_locator: locator,
                last_wardrobe: wardrobe,
            },
        );
        Ok(rx)
    }

    /// 可见玩家集合可能变化（移动、传送、首次入场、离场、造型变更）时通知所有受影响的订阅者。
    /// 若某订阅者看到的列表与上次完全一致，不发送任何字节。
    pub(in crate::authority) fn notify_players_changed(&mut self) {
        if self.presence.5.is_empty() {
            return;
        }
        let targets: Vec<(PlayerId, [u8; 32], DimScope)> = self
            .presence
            .5
             .0
            .iter()
            .filter(|(_, s)| !s.tx.is_closed())
            .map(|(&id, s)| (id, s.ticket, s.scope.clone()))
            .collect();
        self.presence.5 .0.retain(|_, s| !s.tx.is_closed());
        let mut stale = Vec::new();
        for (id, ticket, scope) in targets {
            let allowed = self
                .grants
                .authorize_any(&ticket)
                .is_some_and(|(p, _)| p == id)
                && self.route.dims.admit(id, &scope).is_ok();
            if !allowed {
                stale.push(id);
                continue;
            }
            let Ok((lease, own, players, dig, locator, wardrobe)) = self.in_dim(&scope.dim, |st| {
                let lease = st.presence.0.get(&id).map_or(1, |e| e.lease.max(1));
                let own = st.player_pose(id).unwrap_or_default();
                let players = st.visible(id, &ticket);
                let dig = st.dig_list(&ticket, &players);
                let locator = st.locator_state(&players);
                let wardrobe = st.wardrobe_entries(&players);
                (lease, own, players, dig, locator, wardrobe)
            }) else {
                stale.push(id);
                continue;
            };
            let Some(sub) = self.presence.5 .0.get_mut(&id) else {
                continue;
            };
            let dig_changed = sub.last_dig != dig;
            let loc_changed = sub.last_locator != locator;
            let ward_changed = sub.last_wardrobe != wardrobe;
            if sub.last_players == players && !dig_changed && !loc_changed && !ward_changed {
                continue;
            }
            let dig_opt = dig_changed.then(|| dig.clone());
            let loc_opt = loc_changed.then(|| locator.clone());
            let ward_opt = ward_changed.then(|| mw_wire::WardrobeSnapshot {
                full: true,
                entries: wardrobe.clone(),
            });
            if let Some(frame) = seal_push(lease, own, players.clone(), dig_opt, loc_opt, ward_opt)
            {
                sub.last_players = players;
                sub.last_dig = dig;
                sub.last_locator = locator;
                sub.last_wardrobe = wardrobe;
                sub.seq = sub.seq.wrapping_add(1);
                let _ = sub.tx.send((sub.seq, Some(frame)));
            }
        }
        for id in stale {
            self.presence.5.remove(id);
        }
    }
}

impl AuthorityService {
    /// 验证票据与维度作用域后建立远端玩家位姿主动推送订阅。
    pub(crate) async fn open_player_push(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<PushReceiver> {
        let mut ticket = [0u8; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("presence push access denied")?;
        let scope = DimScope::read(reader).await?;
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::SubscribePlayers(Subscribe {
            ticket,
            scope,
            reply,
        }))?;
        rx.await.context("authority stopped")?
    }
}

impl LiveClient {
    /// 订阅当前维度下其他可见玩家的位姿主动推送流。
    pub async fn subscribe_players(&self, mode: Mode) -> Result<PlayerPushStream> {
        let scope = self.scope();
        let mut req = PRESENCE_PUSH_REQUEST.to_vec();
        req.extend(self.ticket);
        scope.encode_into(&mut req);
        self.session.subscribe_players(mode, &req).await
    }
}
