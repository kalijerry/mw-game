//! 从 `ticker` 拆出：`collect`、`report`。

use super::*;

impl Run {
    /// 后台存档写完了就看结果。被同步存档收走的，结果也从这里来。
    pub(super) fn collect(&mut self) {
        match self.writing.as_ref().map(Receiver::try_recv) {
            None | Some(Err(TryRecvError::Empty)) => {}
            Some(Err(TryRecvError::Disconnected) | Ok(Ok(()))) => self.writing = None,
            Some(Ok(Err(e))) => {
                self.writing = None;
                self.report(Problem::Save(format!("{e:#}")));
            }
        }
    }

    pub(super) fn report(&self, problem: Problem) {
        self.shared.lock().problems.push(problem);
    }
}
