//! 宿主在步间安装读盘结果，复用正常命令的修订、守卫与快照发布，不占用玩家回执。
use super::*;
impl World {
    /// 只供受信宿主提交已去重的内部工作结果。保留玩家零号，不得转发网络命令。
    pub fn install_host_result(
        &mut self,
        target: &str,
        payload: Vec<u8>,
    ) -> Result<Receipt, CommandError> {
        let expected_revision = self
            .revision(target)
            .ok_or_else(|| CommandError::UnknownTarget(target.into()))?;
        self.apply_checked(&RawCmd {
            target: target.into(),
            player: 0,
            op: 0,
            expected_revision,
            payload,
        })
    }

    pub(super) fn apply_checked(&mut self, cmd: &RawCmd) -> Result<Receipt, CommandError> {
        let actual = self
            .revision(&cmd.target)
            .ok_or_else(|| CommandError::UnknownTarget(cmd.target.clone()))?;
        if cmd.expected_revision != actual {
            return Err(CommandError::Stale {
                expected: cmd.expected_revision,
                actual,
            });
        }
        for guard in &self.guards {
            guard(self, cmd).map_err(CommandError::Rejected)?;
        }
        let committed = crate::joint::between_ticks(self, cmd)?;
        let tick_ms = u64::from(self.cfg.tick_ms);
        let target_node = self
            .batches
            .iter_mut()
            .flat_map(|b| b.nodes.iter_mut())
            .find(|n| n.name == cmd.target)
            .expect("已核对系统和修订");
        let output = match committed {
            Some(output) => output,
            None => target_node
                .system
                .command_as(cmd.player, self.now_ms, &cmd.payload)
                .map_err(CommandError::Rejected)?,
        };
        target_node.revision += 1;
        let now = self.now_ms;
        target_node.due = crate::joint::next_due(
            target_node.system.wake_after_command(now),
            target_node.due,
            now,
            tick_ms,
        );
        target_node.publish(&mut self.views);
        let receipt = Receipt {
            revision: target_node.revision,
            output,
        };
        Ok(receipt)
    }
}
