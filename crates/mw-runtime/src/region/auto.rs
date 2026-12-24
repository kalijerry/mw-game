//! 从 `region` 拆出：`auto`、`resolve`、`new` 等。

use super::*;

impl std::fmt::Debug for SimPool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SimPool")
            .field("threads", &self.threads())
            .finish()
    }
}

impl ThreadBudget {
    /// 默认分配：先留 2 个线程给主线程与 IO（核心不足 4 个时只留 1 个），
    /// 其余约四分之一给模拟、其余给区块。模拟线程没有固定上限，
    /// 只受剩余核心数约束。结果只影响速度，不影响游戏结果。
    pub fn auto(available: usize) -> Self {
        let n = available.max(1);
        let reserved = if n >= 4 { 2 } else { 1 };
        let rest = n.saturating_sub(reserved).max(1);
        let sim = (rest / 4).max(1);
        let chunks = rest.saturating_sub(sim).max(1);
        Self {
            sim,
            chunks,
            reserved,
        }
    }
}

impl ThreadMode {
    /// 换算为具体预算。手动模式保留 `reserved` 的自动值，仅作显示。
    pub fn resolve(self, available: usize) -> ThreadBudget {
        let auto = ThreadBudget::auto(available);
        match self {
            Self::Auto => auto,
            Self::Manual { sim, chunks } => ThreadBudget {
                sim: sim.max(1),
                chunks: chunks.max(1),
                reserved: auto.reserved,
            },
        }
    }
}

impl SimPool {
    /// 创建包含 `threads` 个工作线程的模拟线程池（至少 1 个）。
    pub fn new(threads: usize) -> Result<Self, String> {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads.max(1))
            .thread_name(|i| format!("mw-sim-{i}"))
            .build()
            .map(|p| Self(Arc::new(p)))
            .map_err(|e| e.to_string())
    }

    /// 按线程预算中的 `sim` 创建模拟线程池。
    pub fn for_budget(budget: ThreadBudget) -> Result<Self, String> {
        Self::new(budget.sim)
    }

    /// 线程池内的工作线程数。
    pub fn threads(&self) -> usize {
        self.0.current_num_threads()
    }

    /// 以受控并行原语借用此线程池。
    pub fn par(&self) -> Par<'_> {
        Par::with_pool(&self.0)
    }

    pub(crate) fn inner(&self) -> Arc<rayon::ThreadPool> {
        Arc::clone(&self.0)
    }
}

impl WorldWorkers {
    /// 只在选定存档中的真实配置后调用。稳定世界和单线程测试世界直接在调用线程运行。
    pub fn new(
        profile: &crate::profile::WorldProfile,
        mut budget: ThreadBudget,
    ) -> Result<Self, String> {
        budget.chunks = budget.chunks.max(1);
        budget.reserved = budget.reserved.max(1);
        budget.sim = if profile.sim.sharded() {
            budget.sim.max(1)
        } else {
            1
        };
        let pool = (budget.sim > 1)
            .then(|| SimPool::for_budget(budget))
            .transpose()?;
        if let Some(pool) = &pool {
            budget.sim = pool.threads();
        }
        Ok(Self { budget, pool })
    }

    /// 本局的有效预算，不写入存档。
    pub fn budget(&self) -> ThreadBudget {
        self.budget
    }

    /// 供独立世界的装配入口复用同一模拟池。
    pub fn pool(&self) -> Option<&SimPool> {
        self.pool.as_ref()
    }

    /// 供确定性切片任务复用同一模拟池。没有池时保持串行。
    pub fn par(&self) -> Par<'_> {
        self.pool().map_or_else(Par::serial, SimPool::par)
    }
}
