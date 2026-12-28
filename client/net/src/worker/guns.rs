//! 舰炮独立查询。复用进场信号，查询不携带载具方块，不阻塞驾驶和命令回执。

use super::vehicles::Watching;
use super::{Duration, Instant, SessionEvent, Worker};
use crate::{CommandFailure, PredictionId, Transport, VehicleAsk};
use mw_network::authority::{AuthorityCommand, GunAction};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::MissedTickBehavior;

const ACTIVE: Duration = Duration::from_millis(100);
const IDLE: Duration = Duration::from_millis(500);
/// 活跃时让每次往返 300 毫秒的线路也能连续收到状态。
const PIPELINE: usize = 4;

impl Worker {
    /// 瞄准时会连续修正。同一炮位只替换队尾还没有操作号的角度，不跨过装填、开火或其他操作。
    pub(super) fn replace_aim(&mut self, prediction: PredictionId, cmd: &AuthorityCommand) -> bool {
        let AuthorityCommand::Gun(new) = cmd else {
            return false;
        };
        let Some((id, AuthorityCommand::Gun(old))) = self.queued_cmds.back_mut() else {
            return false;
        };
        if old.space != new.space
            || old.ring != new.ring
            || !matches!(old.action, GunAction::Aim { .. })
            || !matches!(new.action, GunAction::Aim { .. })
        {
            return false;
        }
        let dropped = std::mem::replace(id, prediction);
        *old = *new;
        self.emit(SessionEvent::CommandErr {
            prediction: dropped,
            op: None,
            failure: CommandFailure::NotSent,
            error: super::attacks::REAIMED.to_owned(),
            refusal: None,
        });
        true
    }

    pub(super) fn watch_guns(&self, mut scene: watch::Receiver<Option<VehicleAsk>>) -> Watching {
        let client = self.client.clone();
        let (mode, events) = (self.cfg.mode, self.event_tx.clone());
        Watching::new(tokio::spawn(async move {
            let mut ticker = tokio::time::interval(ACTIVE);
            ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
            let mut flying = JoinSet::new();
            let mut active = false;
            let mut next = Instant::now();
            let mut limit = 1;
            let mut sent = 0u64;
            let mut last = None;
            loop {
                tokio::select! {
                    _ = ticker.tick() => {
                        if scene.borrow_and_update().is_none() {
                            flying.abort_all();
                            last = None;
                            if scene.changed().await.is_err() {
                                return;
                            }
                            continue;
                        }
                        if Instant::now() < next || flying.len() >= limit {
                            continue;
                        }
                        if !active {
                            next = Instant::now() + IDLE;
                        }
                        sent += 1;
                        let client = client.clone();
                        flying.spawn(async move {
                            (sent, client.scope(), client.fetch_guns(mode).await)
                        });
                    }
                    Some(done) = flying.join_next(), if !flying.is_empty() => {
                        let Ok((serial, scope, Ok((transport, frame)))) = done else {
                            active = false;
                            continue;
                        };
                        // 同一步可能在发令前后各有一帧。按步数、同一步按请求顺序取最新。
                        let stamp = (frame.step, serial);
                        if client.ensure_current(&scope).is_err()
                            || last.as_ref().is_some_and(|(dim, prev)| dim == &scope && stamp <= *prev) {
                            continue;
                        }
                        last = Some((scope, stamp));
                        limit = if transport == Transport::Quic { PIPELINE } else { 1 };
                        let was_active = active;
                        active = !frame.turrets.is_empty() || !frame.shells.is_empty() || !frame.events.is_empty();
                        if active && !was_active {
                            next = Instant::now();
                        }
                        if events.send(SessionEvent::Guns(frame)).is_err() {
                            return;
                        }
                    }
                }
            }
        }))
    }
}
