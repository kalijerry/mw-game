//! 配电优先级与排水泵整数确定性结算。
//!
//! 对应提案第五节例一：
//! - 支路每秒最多供 `30`，灯带需 `5`，水泵需 `20`，货梯需 `15`（全开差 `10`）。
//! - 灯带保留最高优先级；余量不足时可在排水泵与货梯之间切换分配。
//! - 供电每秒读一次，断电停泵水位不变；排出端满罐时不继续耗能也不提前开门。

use crate::rules::{DRY_ML, FLOODED_ML, PUMP_ML_PER_MS};

/// 共享支路默认每秒供电上限。
pub const BRANCH_CAPACITY_W: u32 = 30;
/// 主路灯带每秒耗电。
pub const LAMP_LOAD_W: u32 = 5;
/// 排水泵每秒耗电。
pub const PUMP_LOAD_W: u32 = 20;
/// 货梯每秒耗电。
pub const LIFT_LOAD_W: u32 = 15;

/// 余量不足时排水泵与货梯的分配优先级（灯带始终优先）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PowerPriority {
    /// 先保排水泵，余量够再开货梯。
    #[default]
    PumpFirst,
    /// 先保货梯，余量够再开排水泵。
    LiftFirst,
}

/// 支路上的设备开机请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerRequest {
    /// 是否请求灯带。
    pub lamp: bool,
    /// 是否请求排水泵（到达开通线后应为 `false`）。
    pub pump: bool,
    /// 是否请求货梯。
    pub lift: bool,
}

/// 一次整数配电分配的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerAllocation {
    /// 灯带是否得电。
    pub lamp_on: bool,
    /// 排水泵是否得电。
    pub pump_on: bool,
    /// 货梯是否得电。
    pub lift_on: bool,
    /// 灯带实际占用功率。
    pub lamp_used: u32,
    /// 排水泵实际占用功率。
    pub pump_used: u32,
    /// 货梯实际占用功率。
    pub lift_used: u32,
    /// 支路剩余未分配功率。
    pub remaining: u32,
    /// 排水泵因功率不足还差的功率（未请求或已得电时为 `0`）。
    pub pump_shortfall: u32,
    /// 货梯因功率不足还差的功率（未请求或已得电时为 `0`）。
    pub lift_shortfall: u32,
}

/// 按整秒支路容量、请求与优先级做确定性整数分配。
pub fn allocate(capacity: u32, req: PowerRequest, priority: PowerPriority) -> PowerAllocation {
    let mut avail = capacity;
    let (lamp_on, lamp_used) = if req.lamp && avail >= LAMP_LOAD_W {
        avail -= LAMP_LOAD_W;
        (true, LAMP_LOAD_W)
    } else {
        (false, 0)
    };
    let try_pump = |avail: &mut u32| -> (bool, u32, u32) {
        if !req.pump {
            (false, 0, 0)
        } else if *avail >= PUMP_LOAD_W {
            *avail -= PUMP_LOAD_W;
            (true, PUMP_LOAD_W, 0)
        } else {
            (false, 0, PUMP_LOAD_W - *avail)
        }
    };
    let try_lift = |avail: &mut u32| -> (bool, u32, u32) {
        if !req.lift {
            (false, 0, 0)
        } else if *avail >= LIFT_LOAD_W {
            *avail -= LIFT_LOAD_W;
            (true, LIFT_LOAD_W, 0)
        } else {
            (false, 0, LIFT_LOAD_W - *avail)
        }
    };

    let ((pump_on, pump_used, pump_shortfall), (lift_on, lift_used, lift_shortfall)) =
        match priority {
            PowerPriority::PumpFirst => {
                let p = try_pump(&mut avail);
                let l = try_lift(&mut avail);
                (p, l)
            }
            PowerPriority::LiftFirst => {
                let l = try_lift(&mut avail);
                let p = try_pump(&mut avail);
                (p, l)
            }
        };

    PowerAllocation {
        lamp_on,
        pump_on,
        lift_on,
        lamp_used,
        pump_used,
        lift_used,
        remaining: avail,
        pump_shortfall,
        lift_shortfall,
    }
}

/// 按每秒读电一次推进的排水与能耗核算器（纯规则、步长无关）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DrainageAccount {
    /// 当前积水（毫升）。
    pub water_ml: u64,
    /// 排出端剩余容量（毫升）；`None` 表示足够大。
    pub output_free_ml: Option<u64>,
    /// 累计已转走水量（毫升）。
    pub pumped_ml: u64,
    /// 灯带累计运行毫秒。
    pub lamp_run_ms: u64,
    /// 排水泵累计运行毫秒。
    pub pump_run_ms: u64,
    /// 货梯累计运行毫秒。
    pub lift_run_ms: u64,
    /// 当前支路容量。
    pub capacity_w: u32,
    /// 当前分配优先级。
    pub priority: PowerPriority,
    /// 是否请求货梯。
    pub lift_requested: bool,
    /// 最近一次每秒读电的外部供电状态。
    pub grid_powered: bool,
}

impl Default for DrainageAccount {
    fn default() -> Self {
        Self {
            water_ml: FLOODED_ML,
            output_free_ml: None,
            pumped_ml: 0,
            lamp_run_ms: 0,
            pump_run_ms: 0,
            lift_run_ms: 0,
            capacity_w: BRANCH_CAPACITY_W,
            priority: PowerPriority::PumpFirst,
            lift_requested: false,
            grid_powered: false,
        }
    }
}

impl DrainageAccount {
    /// 当前这一秒的配电分配快照。
    pub fn allocation(&self) -> PowerAllocation {
        let cap = if self.grid_powered {
            self.capacity_w
        } else {
            0
        };
        let pump_need = self.water_ml > DRY_ML && self.output_free_ml != Some(0);
        allocate(
            cap,
            PowerRequest {
                lamp: true,
                pump: pump_need,
                lift: self.lift_requested,
            },
            self.priority,
        )
    }

    /// 排出端是否已满（水位仍在开通线之上时为堵塞停泵）。
    pub fn tank_full(&self) -> bool {
        self.water_ml > DRY_ML && self.output_free_ml == Some(0)
    }

    /// 距开通线还需转走的水量（毫升）。
    pub fn remaining_to_open_ml(&self) -> u64 {
        self.water_ml.saturating_sub(DRY_ML)
    }

    /// 按整毫秒推进（例如每秒读电后推进 `1000` 毫秒）；到达开通线或排出端满即停泵不计能耗。
    pub fn step_ms(&mut self, ms: u64) -> PowerAllocation {
        let alloc = self.allocation();
        if alloc.lamp_on {
            self.lamp_run_ms = self.lamp_run_ms.saturating_add(ms);
        }
        if alloc.pump_on {
            let max_by_line = self.water_ml.saturating_sub(DRY_ML);
            let max_by_out = self.output_free_ml.unwrap_or(u64::MAX);
            let moved = ms
                .saturating_mul(PUMP_ML_PER_MS)
                .min(max_by_line)
                .min(max_by_out);
            self.water_ml -= moved;
            self.pumped_ml = self.pumped_ml.saturating_add(moved);
            if let Some(free) = self.output_free_ml.as_mut() {
                *free -= moved;
            }
            let active_ms = moved / PUMP_ML_PER_MS;
            self.pump_run_ms = self.pump_run_ms.saturating_add(active_ms);
        }
        if alloc.lift_on {
            self.lift_run_ms = self.lift_run_ms.saturating_add(ms);
        }
        alloc
    }

    /// 累计灯带耗能（整数，每秒 `LAMP_LOAD_W`）。
    pub fn lamp_energy(&self) -> u64 {
        (self.lamp_run_ms / 1000).saturating_mul(u64::from(LAMP_LOAD_W))
    }

    /// 累计排水泵耗能（整数，每秒 `PUMP_LOAD_W`）。
    pub fn pump_energy(&self) -> u64 {
        (self.pump_run_ms / 1000).saturating_mul(u64::from(PUMP_LOAD_W))
    }

    /// 累计货梯耗能（整数，每秒 `LIFT_LOAD_W`）。
    pub fn lift_energy(&self) -> u64 {
        (self.lift_run_ms / 1000).saturating_mul(u64::from(LIFT_LOAD_W))
    }
}
