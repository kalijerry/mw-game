//! 从 `world` 拆出：`submit`、`step`、`advance` 等。

use super::*;

impl World {
    /// 按幂等账本和预期修订号提交一条外部命令。
    pub fn submit(&mut self, cmd: RawCmd) -> Result<Receipt, CommandError> {
        self.refuse_if_poisoned()?;
        match self.commands.lookup(&cmd) {
            Lookup::Hit(receipt) => return Ok(receipt),
            Lookup::Conflict => return Err(CommandError::Conflict),
            Lookup::Retired => return Err(CommandError::Rejected("操作编号已退役".into())),
            Lookup::Miss => {}
        }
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
            guard(self, &cmd).map_err(CommandError::Rejected)?;
        }
        let receipt = self.commit_command(&cmd)?;
        self.commands.record(&cmd, receipt.clone());
        Ok(receipt)
    }

    /// 推进一个固定步长 `tick_ms`。
    pub fn step(&mut self) -> Result<StepReport, RunError> {
        self.advance(u64::from(self.cfg.tick_ms))
    }

    /// 推进指定的整数游戏毫秒，跳过没有任何系统到期的空步。
    pub fn advance(&mut self, ms: u64) -> Result<StepReport, RunError> {
        exec::advance(self, ms)
    }

    /// 计算当前全部系统状态与世界时钟的确定性 64 位摘要。
    pub fn digest(&self) -> u64 {
        let mut nodes = Vec::new();
        for batch in &self.batches {
            for node in &batch.nodes {
                nodes.push(node);
            }
        }
        nodes.sort_unstable_by_key(|n| n.name);

        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        feed(&mut h, &self.now_ms.to_le_bytes());
        // 未消费事件计数是宿主诊断，瞬时通知不会随存档回放。
        // 保留原零计数的摘要格式，不让观察者数量改变业务摘要。
        feed(&mut h, &0_u64.to_le_bytes());
        for node in nodes {
            feed(&mut h, node.name.as_bytes());
            feed(&mut h, &node.version.to_le_bytes());
            feed(&mut h, &node.revision.to_le_bytes());
            let bytes = node.system.save();
            feed(&mut h, &(bytes.len() as u64).to_le_bytes());
            feed(&mut h, &bytes);
        }
        h
    }

    /// 将当前世界时钟、注册表名称表、命令账本和各系统域写入存储。
    pub fn save(&self, store: &mut dyn StateStore) -> Result<(), SaveError> {
        if let Some(why) = &self.poisoned {
            return Err(SaveError::Format(format!("世界已置毒，拒绝存档：{why}")));
        }
        save_world(self, store)
    }

    /// 从存储校验、迁移并原子恢复全部系统状态，保留未启用模块域。
    pub fn load(&mut self, store: &mut dyn StateStore) -> Result<LoadReport, SaveError> {
        load_world(self, store)
    }
}
