//! 写操作回执收尾与关联后台轮询唤醒：从 `writes.rs` 拆出，确保 0 Hz 休眠态及时感知变动。

use super::Pending;
use crate::worker::Worker;
use crate::{CommandFailure, SessionEvent};
use mw_network::authority::{AuthorityCommand, CommandOutcome, RefuseRule};
use std::time::{Duration, Instant};

impl Worker {
    pub(in crate::worker) async fn finish(&mut self, pending: Pending, outcome: CommandOutcome) {
        let Pending {
            prediction,
            op,
            cmd,
            ..
        } = pending;
        self.outbox.on_result(op);
        match outcome {
            CommandOutcome::Applied(receipt) => self.emit(SessionEvent::CommandAck {
                prediction,
                op,
                receipt,
            }),
            CommandOutcome::NotExecuted(why) => {
                if matches!(cmd, AuthorityCommand::Pickup { .. })
                    && matches!(why.rule, RefuseRule::TargetGone | RefuseRule::Missing)
                {
                    self.last_sync_at = Instant::now() - Duration::from_secs(10);
                    self.drops.poke();
                }
                self.emit(SessionEvent::CommandErr {
                    prediction,
                    op: Some(op),
                    failure: CommandFailure::NotExecuted,
                    error: why.to_string(),
                    refusal: Some(why),
                });
                return;
            }
            CommandOutcome::Unknown => self.emit(SessionEvent::CommandErr {
                prediction,
                op: Some(op),
                failure: CommandFailure::Unknown,
                error: "command outcome unknown, refreshing authoritative state".to_owned(),
                refusal: None,
            }),
        }
        // 重生：位置由服务端定。回执之后取回权威位置，按入场处理（暂停上报、等碰撞区块）。
        if matches!(cmd, AuthorityCommand::Respawn) {
            let before = self.client.scope();
            match self.client.fetch_spawn(self.cfg.mode).await {
                // 死在别的维度时服务端顺手换回床所在的维度或主维度。
                Ok(spawn) if spawn.scope != before => {
                    self.dimension_changed(spawn.scope, spawn.feet)
                }
                Ok(spawn) => self.install_spawn(spawn.feet),
                Err(e) => self.enter_reconnect(e.to_string()),
            }
            self.last_inv_at = Instant::now() - Duration::from_secs(10);
            return;
        }
        // 背包、拾取、攻击、合成、清格、丢出、载具与创造取物不改某个已知区块的方块。背包本身下一轮轮询取回。
        self.last_inv_at = Instant::now() - Duration::from_secs(10);
        if matches!(cmd, AuthorityCommand::Vehicle { .. }) {
            self.vehicles.poke();
            return;
        }
        if matches!(cmd, AuthorityCommand::Pickup { .. }) {
            self.drops.poke();
            if let CommandOutcome::Applied(receipt) = outcome {
                self.refresh_after_pickup(receipt.chunk).await;
            }
            return;
        }
        if matches!(
            cmd,
            AuthorityCommand::Attack { .. }
                | AuthorityCommand::Craft { .. }
                | AuthorityCommand::FillGrid { .. }
                | AuthorityCommand::ChainCraft { .. }
                | AuthorityCommand::Throw { .. }
                | AuthorityCommand::Intent { .. }
        ) || cmd.in_craft()
        {
            self.drops.poke();
            return;
        }
        if matches!(
            cmd,
            AuthorityCommand::Inv { .. }
                | AuthorityCommand::Eat { .. }
                | AuthorityCommand::Shoot { .. }
                | AuthorityCommand::Boat { .. }
                | AuthorityCommand::Gun(_)
                | AuthorityCommand::Deck(_)
                | AuthorityCommand::GridClear
                | AuthorityCommand::Palette { .. }
                | AuthorityCommand::PickBlock { .. }
        ) {
            return;
        }
        // 方块编辑可能触发掉落生成或重力方块离地，同时唤醒掉落物与载具查询。
        self.vehicles.poke();
        self.drops.poke();
        // 先给主线程标记等待核对。只有后续的完整场景能取代预测，不能用地形修订和场景修订交叉比较。
        let pos = cmd.chunk_pos();
        self.cooldowns.remove(&pos);
        self.views.remove(&pos);
        self.refetch_now(pos).await;
    }
}
