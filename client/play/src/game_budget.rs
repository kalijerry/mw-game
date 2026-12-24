//! 本局的调度资源：远程局的线程预算与实际生效的线程数。

use crate::game::VoxelGame;
use mw_runtime::ThreadBudget;

pub(crate) fn serial_budget(chunks: usize) -> ThreadBudget {
    ThreadBudget {
        sim: 1,
        chunks,
        reserved: 1,
    }
}

impl VoxelGame {
    /// 本地工场的有效线程数。独立设备页可并行，不改变世界分区模式。
    #[cfg(feature = "factory")]
    pub fn industry_threads(&self) -> usize {
        self.industry_pool
            .as_ref()
            .map_or(1, mw_runtime::SimPool::threads)
    }

    /// 本次会话实际生效的线程预算。流式线程创建受限时，显示已启动的数量。
    pub fn thread_budget(&self) -> ThreadBudget {
        ThreadBudget {
            chunks: self.dim.streamer.worker_threads(),
            ..self.workers.budget()
        }
    }
}
