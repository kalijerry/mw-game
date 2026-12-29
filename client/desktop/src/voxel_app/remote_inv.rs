//! 联机背包与拾取转发：命令按序发出；只要仍有命令在途就暂存服务端背包，落定后再覆盖预测。

#[cfg(feature = "factory")]
mod config;
mod forward;
mod look;
#[cfg(feature = "factory")]
mod machine;
#[cfg(feature = "vault")]
mod vault;

use super::Play;
use mw_net::PredictionId;
use mw_play::Tell;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 箱子或熔炉窗口开启后定期复核目标。
const BOX_POLL_SECS: f32 = 2.0;

#[derive(Clone, Copy)]
enum Feedback {
    Normal(Tell),
    #[cfg(feature = "factory")]
    Config(config::Target),
}

#[derive(Default)]
pub(crate) struct RemoteInv {
    /// 已发出、回执还没到的背包与拾取命令。
    pending: BTreeSet<PredictionId>,
    /// 最近一份服务端背包：是否创造、编码字节。
    latest: Option<(bool, Vec<u8>)>,
    /// 最近一次装进界面的那份，本机先改过背包的命令被拒时装回去。
    #[cfg(feature = "vault")]
    adopted: Option<(bool, Vec<u8>)>,
    /// 发出时本机已经先改了背包的命令。
    #[cfg(feature = "vault")]
    predicted: BTreeSet<PredictionId>,
    /// 已经问过服务端、等着开窗的箱子。
    awaiting_chest: Option<BlockPos>,
    /// 箱子或熔炉发过命令、吸物箱附近的掉落减少，等命令落定后重新取一次服务端内容。
    pub(super) chest_dirty: bool,
    /// 距上次向服务端取容器内容过去的秒数。
    box_poll: f32,
    /// 准星指着的箱子。
    look: look::LookSync,
    /// 结论要告诉玩家的命令（进食、开门、睡觉）。
    tell: BTreeMap<PredictionId, Feedback>,
    #[cfg(feature = "factory")]
    copies: config::Copies,
    /// 联机机器窗口的同步状态。
    #[cfg(feature = "factory")]
    machine: machine::MachineSync,
    #[cfg(feature = "vault")]
    vault: vault::VaultSync,
}

impl RemoteInv {
    /// 打开着的箱子内容过期了，命令落定后重新问。
    pub(crate) fn stale(&mut self) {
        self.chest_dirty = true;
    }

    pub(super) fn offer(&mut self, creative: bool, data: Vec<u8>) {
        self.latest = Some((creative, data));
    }

    /// 返回开窗、刷新或忽略。有命令在途时保留刷新标记，等预测落定再取一次，避免错过最后一份发布。
    pub(super) fn chest_arrived(
        &mut self,
        pos: BlockPos,
        current: Option<BlockPos>,
    ) -> Option<bool> {
        if self.awaiting_chest == Some(pos) {
            self.awaiting_chest = None;
            return Some(true);
        }
        if current != Some(pos) {
            return None;
        }
        if !self.settled() {
            self.chest_dirty = true;
            return None;
        }
        Some(false)
    }

    /// 没有命令在途。
    pub(crate) fn settled(&self) -> bool {
        self.pending.is_empty()
    }

    pub(super) fn chest_failed(&mut self, pos: BlockPos) {
        if self.awaiting_chest == Some(pos) {
            self.awaiting_chest = None;
        }
    }

    /// 记下一条已发出的联机命令及其提示方式。
    pub(super) fn note_sent(&mut self, key: PredictionId, tell: Tell) {
        self.pending.insert(key);
        if tell != Tell::Quiet {
            self.tell.insert(key, Feedback::Normal(tell));
        }
    }

    /// 取走这条命令的提示方式；不需要提示的命令返回 `Tell::Quiet`。
    pub(super) fn take_tell(&mut self, prediction: PredictionId) -> Tell {
        match self.tell.remove(&prediction) {
            Some(Feedback::Normal(tell)) => tell,
            _ => Tell::Quiet,
        }
    }

    /// 命令没成。本机先改过背包的话装回服务端上一份，返回是否如此。
    pub(super) fn roll_back(&mut self, prediction: PredictionId) -> bool {
        #[cfg(feature = "vault")]
        if self.predicted.remove(&prediction) {
            if self.latest.is_none() {
                self.latest = self.adopted.clone();
            }
            return true;
        }
        let _ = prediction;
        false
    }

    /// 命令有了结论。返回它是否是这里发出的命令。
    pub(super) fn settle(&mut self, prediction: PredictionId) -> bool {
        #[cfg(feature = "vault")]
        self.predicted.remove(&prediction);
        self.pending.remove(&prediction)
    }
}

impl Play {
    /// 同一帧里换格又挖放时，选格要排在改动前面，不然服务端还按上一格的东西算。
    pub(super) fn forward_remote_select(&mut self) {
        let Some(session) = &self.net else { return };
        let Some(cmd) = self.game.remote_select_cmd() else {
            return;
        };
        if let Some(key) = session.send(mw_net_glue::session_cmd(cmd)) {
            self.remote_inv.pending.insert(key);
        }
    }

    /// 每帧在界面处理完输入之后调用。
    pub(super) fn forward_remote_inventory(&mut self, dt: f32) {
        self.vui.set_online(self.net.is_some());
        if self.wire(|w| w.forward(dt)).is_none() {
            // 单机：窗口里的格子操作撤销预测后经 `mw-actions` 提交。
            self.vui.stage_window_ops(&mut self.game);
        }
    }
}

#[cfg(all(test, feature = "factory"))]
mod clicks_factory;
#[cfg(all(test, feature = "vault"))]
mod clicks_live;
#[cfg(all(test, feature = "farm"))]
mod farm_live;
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chest_reply_during_pending_command_defers_refresh_without_opening_a_closed_window() {
        let mut inv = RemoteInv::default();
        let at = BlockPos::new(2, 3, 4);
        let key = PredictionId(std::num::NonZeroU64::MIN);
        inv.pending.insert(key);
        assert_eq!(inv.chest_arrived(at, None), None);
        assert!(!inv.chest_dirty);
        assert_eq!(inv.chest_arrived(at, Some(at)), None);
        assert!(inv.chest_dirty);
        assert!(inv.settle(key));
        assert_eq!(inv.chest_arrived(at, Some(at)), Some(false));
        inv.awaiting_chest = Some(at);
        assert_eq!(inv.chest_arrived(at, None), Some(true));
    }
}
