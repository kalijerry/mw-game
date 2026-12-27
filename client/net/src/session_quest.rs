//! 任务书：取状态和发操作走同一个请求，结果以 [`SessionEvent::Quests`] 回来。

use crate::{NetSession, QuestCommand, WorkerMsg};

impl NetSession {
    /// 向服务端取任务书，可顺带执行一个操作。`have` 是手里那本书的版本，没有填零。
    ///
    /// 只带版本的查询只留最新一次；操作按发出顺序逐个执行。失败的操作以
    /// [`crate::SessionEvent::QuestFailed`] 回来。
    pub fn sync_quests(&self, have: u64, command: Option<QuestCommand>) {
        let _ = self.cmd_tx.send(WorkerMsg::Quest { have, command });
    }
}
