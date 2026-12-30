//! 从 `lib` 拆出：`dormant_packs`、`owner_config`、`set_range` 等。

use super::*;

impl Drop for LocalHost {
    fn drop(&mut self) {
        for problem in self.shut(None) {
            eprintln!("mw-local-host: {problem:?}");
        }
    }
}

impl LocalHost {
    /// 存档记过、这次没有启用的玩法包，要告诉玩家。
    pub fn dormant_packs(&self) -> &[String] {
        self.service.dormant_packs()
    }

    /// 房主连进来用的配置，交给 [`NetSession::connect_local`]。
    pub fn owner_config(&self) -> LocalConfig {
        LocalConfig {
            service: Arc::clone(&self.service),
            ticket: self.ticket,
            expected_packs: self.requirements().clone(),
        }
    }

    /// 改开放范围和模拟距离，立刻生效。会话之后按新范围要区块；调小后多出来的区块
    /// 在后面收新区块时逐步放掉。第一次交来或视距变了时返回实际开放的水平、上下半径。
    pub fn set_range(&mut self, session: &NetSession, range: Range) -> Option<[u8; 2]> {
        let before = self.asked.replace(range);
        if before != Some(range) {
            range.apply(&self.grants);
        }
        let open = self.grants.view_of(OWNER);
        session.set_open_range(open, self.grants.sim_distance());
        before.is_none_or(|b| b.view != range.view).then_some(open)
    }

    /// 停住或继续。停住时等待正在做的那一拍做完后返回，之后世界不推进、操作不发、在场租约不走。
    pub fn set_paused(&self, session: &NetSession, paused: bool) {
        self.change_pause(session, paused, true);
    }

    /// 请求停住或继续。暂停立即阻止新的一拍并冻结后续操作，在途的一拍结束后停住在场租约时钟。
    /// 有在途的一拍时立即返回。可用 [Self::is_paused] 查询是否已经停住。
    pub fn request_paused(&self, session: &NetSession, paused: bool) {
        self.change_pause(session, paused, false);
    }

    fn change_pause(&self, session: &NetSession, paused: bool, wait_for_tick: bool) {
        if let Some(ticker) = &self.ticker {
            ticker.change_pause(&self.service, paused, wait_for_tick, |held| {
                session.hold(held)
            });
        } else {
            if paused {
                session.hold(true);
            }
            self.service.set_paused(paused);
            if !paused {
                session.hold(false);
            }
        }
    }

    /// 是否已确认停住，且在场租约时钟也已停住。
    pub fn is_paused(&self) -> bool {
        self.service.is_paused()
    }

    /// 等已请求的手动存档完成，再做一次存档，写到盘上才返回。暂停时也能用。
    pub fn save(&self) -> Result<(), Problem> {
        self.manual_save.wait();
        manual_save::persist(&self.service, &self.dir)
    }

    /// 取走上次之后推进和存档出的问题。
    /// 手动存档只保留最近一次尚未取走的失败，后续成功也不会清除它。
    pub fn take_problems(&self) -> Vec<Problem> {
        let mut problems = self.ticker.as_ref().map_or_else(Vec::new, Ticker::problems);
        problems.extend(self.manual_save.take_problem());
        problems
    }

    /// 按固定顺序退出，返回途中的问题。存档没写成时不做备份。
    pub fn close(mut self, session: Option<NetSession>, backup: Option<Backup>) -> Vec<Problem> {
        if let Some(session) = session {
            session.close();
        }
        self.shut(backup)
    }

    pub(super) fn shut(&mut self, backup: Option<Backup>) -> Vec<Problem> {
        let Some(ticker) = self.ticker.take() else {
            return Vec::new();
        };
        // 先让局域网里的人断开，之后的存档里就是他们最后的样子。
        self.close_lan();
        let mut problems = ticker.stop();
        problems.extend(self.manual_save.stop());
        let saved = manual_save::persist(&self.service, &self.dir);
        self.service.close();
        match (saved, backup) {
            (Err(e), _) => problems.push(e),
            (Ok(()), Some(b)) => {
                if let Err(e) = mw_save::backup::create_backup(&self.dir, b.stamp, b.keep) {
                    problems.push(Problem::Backup(e.to_string()));
                }
            }
            (Ok(()), None) => {}
        }
        problems
    }
}
