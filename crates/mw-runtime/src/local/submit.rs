//! 从 `local` 拆出：`submit`、`save`、`restore_clock`。

use super::*;

impl<S: LocalState> LocalWorld<S> {
    /// 同一玩家的同一操作最多执行一次，旧回执也适用于暂时停用的模块。
    pub fn submit(&mut self, cmd: RawCmd) -> Result<Receipt, CommandError> {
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
        let revision = actual
            .checked_add(1)
            .ok_or_else(|| CommandError::Rejected("修订号溢出".into()))?;
        let output = self
            .state
            .command(&cmd, self.now_ms)
            .map_err(CommandError::Rejected)?;
        let receipt = Receipt { revision, output };
        self.revisions.insert(cmd.target.clone(), revision);
        self.bump_writes(&cmd.target);
        self.commands.record(&cmd, receipt.clone());
        Ok(receipt)
    }

    /// 在所有设备保存成功后再写共同的时钟、修订和回执。
    pub fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.state.save_domains(store);
        if !failed.is_empty() {
            return failed;
        }
        let mut w = Writer::new();
        w.u32(1)
            .u64(self.now_ms)
            .u32(self.remainder_ns)
            .u32(self.revisions.len() as u32);
        for (id, rev) in &self.revisions {
            w.str(id).u64(*rev);
        }
        self.commands.encode(&mut w);
        if let Err(e) = store.write_state(DOMAIN, &w.finish()) {
            failed.push(format!("{DOMAIN}：{e}"));
        }
        failed
    }

    /// 装配时读入宿主元数据，再由设备按该时钟恢复各自的业务状态。
    pub fn restore_clock(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store.read_state(DOMAIN).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let mut r = Reader::new(&bytes);
        if r.u32()? != 1 {
            return Err("不支持的单机运行时存档版本".into());
        }
        let now_ms = r.u64()?;
        let remainder_ns = r.u32()?;
        if remainder_ns >= 1_000_000 || now_ms < self.now_ms {
            return Err("单机运行时存档时钟无效".into());
        }
        let mut saved = BTreeMap::new();
        for _ in 0..r.u32()? {
            let id = r.str()?;
            if !valid_id(id) || saved.insert(id, r.u64()?).is_some() {
                return Err(format!("重复或无效的模块 {id}"));
            }
        }
        let commands = CommandLog::decode(&mut r)?;
        if !r.is_empty() {
            return Err("单机运行时存档含有尾部数据".into());
        }
        self.state.align(now_ms, store)?;
        for (id, rev) in &mut self.revisions {
            *rev = saved.get(id.as_str()).copied().unwrap_or(0);
        }
        self.now_ms = now_ms;
        self.remainder_ns = remainder_ns;
        self.commands = commands;
        Ok(())
    }
}
