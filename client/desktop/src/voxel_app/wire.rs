//! 联机时界面和会话之间的那一层：窗口操作发成命令，服务端的容器、机器、库网内容
//! 和命令结论装回界面。游戏窗口和无画面的自查共用。

pub(crate) use super::remote_inv::RemoteInv;
use crate::voxel_ui::VoxelUi;
use mw_net::{CommandFailure, NetSession, PredictionId, SessionEvent};
use mw_play::{Tell, VoxelGame};
use mw_ui::i18n::{tr, tr_args};

/// 一次转发要用到的东西。提示文字攒在 `notices` 里，由调用方显示。
pub(crate) struct Wire<'a> {
    pub(crate) vui: &'a mut VoxelUi,
    pub(crate) game: &'a mut VoxelGame,
    pub(crate) session: &'a NetSession,
    pub(crate) inv: &'a mut RemoteInv,
    pub(crate) notices: &'a mut Vec<String>,
}

/// 一条事件处理到哪一步。
#[allow(clippy::large_enum_variant)] // 事件原样交回，只在栈上过一手。
pub(crate) enum Handled {
    Done,
    /// 复活命令被确认，调用方收起死亡画面。
    Respawned,
    /// 与界面内容无关，调用方自己处理。
    Left(SessionEvent),
}

impl Wire<'_> {
    pub(crate) fn handle(&mut self, ev: SessionEvent) -> Handled {
        match ev {
            SessionEvent::Inventory { creative, data, .. } => self.inv.offer(creative, data),
            SessionEvent::NearbyStock(entries) => {
                let items = self.vui.ui.items();
                let stock = entries
                    .into_iter()
                    .filter_map(|(key, count)| items.id(&key).map(|id| (id, count)))
                    .collect();
                self.vui.ui.ui.set_nearby_stock(stock);
            }
            SessionEvent::ChestContents { pos, data, .. } => {
                let pos = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
                #[cfg(feature = "factory")]
                if self.run_quick_chest(pos, data.as_deref()) {
                    return Handled::Done;
                }
                let shown = self.vui.open_box_pos();
                let inv = &mut self.inv;
                if inv.looked_arrived(self.game, pos, shown, data.as_deref()) {
                    return Handled::Done;
                }
                let Some(open) = self.inv.chest_arrived(pos, self.vui.open_box_pos()) else {
                    return Handled::Done;
                };
                let Some(data) = data.or_else(|| self.game.is_disposal(pos).then(Vec::new)) else {
                    self.vui.close_lock_target([pos.x, pos.y, pos.z]);
                    self.notices.push(tr("desk.net.chest_gone"));
                    return Handled::Done;
                };
                if let Err(e) = self.vui.adopt_remote_chest(self.game, pos, &data, open) {
                    self.notices
                        .push(tr_args("desk.net.chest_failed", &[("error", &e)]));
                }
            }
            #[cfg(feature = "factory")]
            SessionEvent::MachineContents { pos, data, .. } => {
                self.inv
                    .note_looked_machine(self.game, pos, data.as_deref());
                let bytes = data.as_deref().unwrap_or_default();
                if !self.game.apply_remote_casting(pos, bytes) {
                    self.on_machine_contents(pos, data)
                }
            }
            #[cfg(feature = "factory")]
            SessionEvent::MachineQueryFailed { pos, error } => {
                let open = self.vui.open_machine_pos();
                if !self.inv.only_looked(pos, open) {
                    self.on_machine_failed(pos, &error)
                }
            }
            #[cfg(feature = "vault")]
            ev @ (SessionEvent::VaultContents { .. } | SessionEvent::VaultQueryFailed { .. }) => {
                self.on_vault_event(ev)
            }
            SessionEvent::ChestQueryFailed { pos, error } => {
                let at = mw_world::BlockPos::new(pos[0], pos[1], pos[2]);
                #[cfg(feature = "factory")]
                self.game.remote_quick_failed(at);
                let shown = self.vui.open_box_pos();
                let inv = &mut self.inv;
                if inv.looked_arrived(self.game, at, shown, None) {
                    return Handled::Done;
                }
                self.vui.close_lock_target(pos);
                self.inv
                    .chest_failed(mw_world::BlockPos::new(pos[0], pos[1], pos[2]));
                self.notices
                    .push(tr_args("desk.net.chest_failed", &[("error", &error)]));
            }
            SessionEvent::CommandAck {
                prediction,
                receipt,
                ..
            } => {
                if self.on_command_ack(prediction, receipt.placements) {
                    return Handled::Respawned;
                }
            }
            SessionEvent::CommandErr {
                prediction,
                failure,
                error,
                refusal,
                ..
            } => {
                #[cfg(feature = "factory")]
                if let Some(note) = self.inv.finish_config(
                    prediction,
                    Some(failure),
                    refusal.map(|why| why.to_string()),
                ) {
                    self.inv.settle(prediction);
                    self.notices.push(note);
                    return Handled::Done;
                }
                // 原因已经在聊天里的，不再弹“服务端拒绝”。
                let told = refusal.is_some_and(|why| why.told_in_chat());
                // 背包与拾取没有画面预测；抢拾失败很常见，不打扰玩家。
                // 进食、开门、睡觉被拒时说明原因。
                let tell = self.inv.take_tell(prediction);
                // 正式游戏里也留底：多数是常事，对不上本机画面时靠它查。
                crate::diag::log(
                    mw_telemetry::Level::Warn,
                    "net",
                    &format!("服务端拒绝操作（{tell:?}）：{error}"),
                );
                self.game.remote_refused(tell);
                // 库网存取本机已经先改了画面，被拒要装回去并说明。
                let undone = self.inv.roll_back(prediction);
                if self.inv.settle(prediction) {
                    if undone {
                        self.notices
                            .push(tr_args("desk.net.cmd_err", &[("error", &error)]));
                        return Handled::Done;
                    }
                    // 右键没有处理者的方块也会发使用命令，被拒是常事，不提示。
                    if !told && !matches!(tell, Tell::Quiet | Tell::Use) {
                        self.notices
                            .push(tr_args("desk.net.cmd_err", &[("error", &error)]));
                    }
                    return Handled::Done;
                }
                match failure {
                    CommandFailure::NotSent | CommandFailure::NotExecuted => {
                        self.game.reject_remote_edit(prediction.0)
                    }
                    CommandFailure::Unknown => self.game.await_remote_snapshot(prediction.0),
                }
                if !told {
                    self.notices
                        .push(tr_args("desk.net.cmd_err", &[("error", &error)]));
                }
            }
            other => return Handled::Left(other),
        }
        Handled::Done
    }

    /// 服务端确认了一条命令。`placements` 是回执里的计数位：工厂的使用方块命令
    /// 把结果提示的编码放在这里，0 表示没有提示。返回它是否是复活命令。
    fn on_command_ack(&mut self, prediction: PredictionId, placements: u64) -> bool {
        #[cfg(feature = "factory")]
        self.inv.finish_config(prediction, None, None);
        let mut respawned = false;
        match self.inv.take_tell(prediction) {
            #[cfg(feature = "factory")]
            Tell::Use => {
                if let Some(key) = mw_play::use_notice_key(placements) {
                    self.notices.push(tr(key));
                }
            }
            Tell::VacuumCard => self.notices.push(tr("play.vacuum.toggled")),
            // 跳了夜的话由服务端在聊天栏说。
            Tell::Slept if placements == 0 => self.notices.push(tr("desk.net.slept")),
            Tell::Respawn => {
                self.game.remote_respawned();
                respawned = true;
            }
            _ => {
                let _ = placements;
            }
        }
        self.inv.settle(prediction);
        self.game.await_remote_snapshot(prediction.0);
        respawned
    }

    #[cfg(feature = "factory")]
    fn run_quick_chest(&mut self, pos: mw_world::BlockPos, data: Option<&[u8]>) -> bool {
        let reply = self.game.remote_quick_chest(pos, data);
        if matches!(reply, mw_play::QuickReply::Open) {
            return false;
        }
        self.inv.chest_arrived(pos, None);
        match reply {
            mw_play::QuickReply::Open => unreachable!(),
            mw_play::QuickReply::Done { notes, .. } => self.notices.extend(notes),
            mw_play::QuickReply::Container { op, notes } => {
                self.notices.extend(notes);
                let cmd = mw_net::SessionCmd::Container {
                    pos: [pos.x, pos.y, pos.z],
                    kind: op.kind,
                    slot: op.slot,
                    count: op.count,
                    expect_rev: 0,
                };
                if let Some(key) = self.session.send(cmd) {
                    self.inv.note_sent(key, Tell::Fail);
                }
                if self.vui.open_box_pos() == Some(pos) {
                    self.inv.chest_dirty = true;
                }
            }
        }
        true
    }
}
