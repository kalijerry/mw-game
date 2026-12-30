//! 联机的连接状态徽标和死亡提示。
use super::Play;
use crate::overlay::NetBadgeKind;
use mw_net::{SessionState, Transport};
use mw_ui::i18n::{tr, tr_args};
use mw_world::Coord;

/// 这个连接状态下世界要挂起，等下一次进场。
pub(super) fn suspends_world(state: &SessionState) -> bool {
    !matches!(state, SessionState::Connected { .. })
}

impl Play {
    pub(super) fn apply_net_state(&mut self, state: SessionState) {
        if suspends_world(&state) {
            #[cfg(feature = "factory")]
            {
                let ended = matches!(state, SessionState::Disconnected { .. });
                for note in self.remote_inv.suspend_configs(ended) {
                    self.push_notice(note);
                }
            }
            self.game.reset_remote_life();
            self.game.suspend_remote();
            self.moving.clear_remote_pose_history();
            self.hurt.reset();
        }
        self.peers.connection(&state);
        self.overlay
            .waypoints
            .set_connected(!suspends_world(&state));
        match state {
            SessionState::Connecting => {
                self.overlay.set_net_status(
                    NetBadgeKind::Connecting,
                    tr("desk.net.connecting"),
                    None,
                    false,
                );
            }
            SessionState::Connected { transport, rtt_ms } => {
                let name = match transport {
                    Transport::Quic => "QUIC",
                    Transport::Tcp => "TCP",
                    Transport::Local => "LOCAL",
                };
                self.overlay.set_net_rtt(rtt_ms);
                self.overlay.set_net_status(
                    NetBadgeKind::Connected,
                    tr_args(
                        "desk.net.connected",
                        &[("transport", name), ("rtt", &rtt_ms.to_string())],
                    ),
                    None,
                    false,
                );
                self.sync_cursor();
            }
            SessionState::Reconnecting {
                attempt,
                backoff_ms,
                last_error,
            } => {
                let badge = tr_args(
                    "desk.net.reconnecting",
                    &[("attempt", &attempt.to_string())],
                );
                let detail = tr_args(
                    "desk.net.modal_attempt",
                    &[
                        ("attempt", &attempt.to_string()),
                        ("backoff", &backoff_ms.to_string()),
                        ("error", &last_error),
                    ],
                );
                self.overlay
                    .set_net_status(NetBadgeKind::Reconnecting, badge, Some(detail), true);
                self.sync_cursor();
            }
            SessionState::Disconnected { reason } => {
                self.overlay.set_net_status(
                    NetBadgeKind::Disconnected,
                    tr("desk.net.disconnected"),
                    Some(reason),
                    true,
                );
                self.sync_cursor();
            }
        }
    }
}

impl Play {
    /// 服务端通知本玩家死亡：记死亡点、写聊天，并提示死因与遗物箱。
    ///
    /// 显示与单机相同的死亡画面，按重生键发 `Respawn` 给服务端；本机不自行重生，
    /// 落点以服务端确认后给出的位置为准。
    pub(super) fn on_remote_death(
        &mut self,
        relic: Option<[Coord; 3]>,
        cause: mw_play::DamageSource,
    ) {
        let death = self.game.remote_death(relic, cause);
        self.hurt.reset();
        self.vui.ui.close_windows();
        self.overlay.on_death(&death);
        self.sync_cursor();
        let cause = death.source.cause();
        self.set_notice(tr_args("desk.net.died", &[("cause", cause)]));
    }
}
