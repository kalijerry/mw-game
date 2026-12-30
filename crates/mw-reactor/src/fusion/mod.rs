//! Startup and upkeep are separate from feed reservations and conversion.
mod buffer;
mod save;
mod turbine;
pub use turbine::{Turbine, PLASMA_TURBINE};

/// 单代聚变环的启动、缓冲与端口规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingSpec {
    /// 能级。
    pub tier: u8,
    /// 启动所需缓冲能量（毫单位）。
    pub start_mu: u64,
    /// 缓冲能量上限（毫单位）。
    pub buffer_max_mu: u64,
    /// 维持功率（单位/秒，数值上等于毫单位/毫秒）。
    pub upkeep: u64,
    /// 电网输入口功率上限（单位/秒）。
    pub port_cap: u64,
}

/// 三代聚变环预设规格（索引 `0..3`）。
pub const RINGS: [RingSpec; 3] = [
    RingSpec {
        tier: 5,
        start_mu: 2_000_000_000,
        buffer_max_mu: 2_200_000_000,
        upkeep: 2_000,
        port_cap: 4_860,
    },
    RingSpec {
        tier: 6,
        start_mu: 20_000_000_000,
        buffer_max_mu: 22_000_000_000,
        upkeep: 6_000,
        port_cap: 14_580,
    },
    RingSpec {
        tier: 7,
        start_mu: 200_000_000_000,
        buffer_max_mu: 220_000_000_000,
        upkeep: 18_000,
        port_cap: 43_740,
    },
];

/// 聚变环运行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingState {
    /// 缓冲未达启动能量，正在充能。
    Charging,
    /// 缓冲已达启动能量，处于运行态。
    Running,
    /// 供电不足且缓冲回落至启动线，暂停等待供电恢复。
    Paused,
}

/// 聚变环单批转化配方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recipe {
    /// 单批甲料输入（毫升）。
    pub in_a_ml: u64,
    /// 单批乙料输入（毫升）。
    pub in_b_ml: u64,
    /// 单批耗时（毫秒）。
    pub time_ms: u64,
    /// 单批产出等离子量（毫升）。
    pub plasma_ml: u64,
}
impl Recipe {
    /// 检查四项配方参数是否全部非零。
    pub fn valid(&self) -> bool {
        self.in_a_ml != 0 && self.in_b_ml != 0 && self.time_ms != 0 && self.plasma_ml != 0
    }
}

/// 聚变环运行时状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ring {
    gen: usize,
    recipe: Recipe,
    buffer: u64,
    state: RingState,
    /// Paid upkeep in the active batch. A partial final ms before a
    /// brownout remains paid and its ingredients remain reserved.
    progress_mu: u128,
}

/// 聚变环单次推进的输入消耗与产出结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RingOut {
    /// 本次从电网取用的能量（毫单位）。
    pub grid_in_mu: u64,
    /// 本次产出的等离子体量（毫升）。
    pub plasma_ml_out: u64,
    /// 推进结束后的运行状态。
    pub state: RingState,
    /// 新启动批次预留消耗的甲料（毫升）。
    pub feed_a_used_ml: u64,
    /// 新启动批次预留消耗的乙料（毫升）。
    pub feed_b_used_ml: u64,
    /// 本次实际支付的维持能量（毫单位）。
    pub upkeep_mu: u64,
}

impl Ring {
    /// 创建聚变环，世代索引越界或配方参数含零时返回 [`crate::DecodeError::Invalid`]。
    pub fn try_new(gen: usize, recipe: Recipe) -> Result<Self, crate::DecodeError> {
        if gen >= RINGS.len() || !recipe.valid() {
            return Err(crate::DecodeError::Invalid);
        }
        Ok(Self {
            gen,
            recipe,
            buffer: 0,
            state: RingState::Charging,
            progress_mu: 0,
        })
    }

    /// For a checked preset. Use try_new for external recipe data.
    pub fn new(gen: usize, recipe: Recipe) -> Self {
        Self::try_new(gen, recipe).expect("invalid ring generation or empty recipe")
    }
    /// 当前缓冲能量（毫单位）。
    pub fn buffer_mu(&self) -> u64 {
        self.buffer
    }
    /// 当前运行状态。
    pub fn state(&self) -> RingState {
        self.state
    }
    /// 当前在制批次已支付的维持能量进度（毫单位）。
    pub fn progress_mu(&self) -> u128 {
        self.progress_mu
    }
    /// 高出启动线的缓冲能量可维持的整秒数。
    pub fn reserve_seconds(&self) -> u64 {
        let s = RINGS[self.gen];
        self.buffer.saturating_sub(s.start_mu) / s.upkeep / 1000
    }

    /// Feed arguments are offers, not deposits. Debit only the amounts
    /// reserved for newly started batches, including an unfinished last one.
    /// Lack of feed leaves the ring hot and still paying upkeep.
    pub fn advance(
        &mut self,
        dt_ms: u64,
        grid_supply: u64,
        feed_a_ml: u64,
        feed_b_ml: u64,
    ) -> RingOut {
        let (grid, paid) = self.power(dt_ms, grid_supply);
        let r = self.recipe;
        let cost = u128::from(r.time_ms) * u128::from(RINGS[self.gen].upkeep);
        let active = u128::from(self.progress_mu != 0);
        let total = self.progress_mu + paid;
        let offered = feed_a_ml / r.in_a_ml;
        let available = offered.min(feed_b_ml / r.in_b_ml);
        let started = (total.div_ceil(cost) - active).min(u128::from(available));
        let work = total.min((active + started) * cost);
        self.progress_mu = work % cost;
        RingOut {
            grid_in_mu: crate::bounded(grid),
            upkeep_mu: crate::bounded(paid),
            plasma_ml_out: crate::bounded((work / cost).saturating_mul(u128::from(r.plasma_ml))),
            feed_a_used_ml: started as u64 * r.in_a_ml,
            feed_b_used_ml: started as u64 * r.in_b_ml,
            state: self.state,
        }
    }
}
