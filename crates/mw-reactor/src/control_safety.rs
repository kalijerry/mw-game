//! 控制棒燃耗控制与自动安全停堆规则。
//!
//! 全部使用确定性整数运算，不依赖时钟、浮点或外部 I/O。
//! 与现有 [`crate::fission::Core`] 保持兼容，可独立用于控制策略评估与界面告警提示。

use crate::fission::SHELL_CAPACITY_MHEAT;

/// 控制棒或安全控制器参数校验错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafetyError {
    /// 百分比参数超出 `0..=100` 范围。
    PercentageOutOfRange,
    /// 当前仍有未解除的危险工况，无法复位停堆状态。
    UnsafeToReset,
}

/// 控制棒插入度与目标燃耗配置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RodControl {
    /// 控制棒插入度（`0..=100`）：`0` 为全拔出满功率，`100` 为全插入停堆。
    pub insertion_pct: u8,
    /// 目标燃耗百分比（`0..=100`）：达到后自动建议或执行收棒降功率。
    pub target_burnup_pct: u8,
}

impl RodControl {
    /// 创建控制棒配置并校验百分比范围。
    pub fn new(insertion_pct: u8, target_burnup_pct: u8) -> Result<Self, SafetyError> {
        if insertion_pct > 100 || target_burnup_pct > 100 {
            return Err(SafetyError::PercentageOutOfRange);
        }
        Ok(Self {
            insertion_pct,
            target_burnup_pct,
        })
    }

    /// 设定控制棒插入度（`0..=100`）。
    pub fn set_insertion(&mut self, insertion_pct: u8) -> Result<(), SafetyError> {
        if insertion_pct > 100 {
            return Err(SafetyError::PercentageOutOfRange);
        }
        self.insertion_pct = insertion_pct;
        Ok(())
    }

    /// 设定目标燃耗百分比（`0..=100`）。
    pub fn set_target_burnup(&mut self, target_burnup_pct: u8) -> Result<(), SafetyError> {
        if target_burnup_pct > 100 {
            return Err(SafetyError::PercentageOutOfRange);
        }
        self.target_burnup_pct = target_burnup_pct;
        Ok(())
    }

    /// 当前插入度对应的有效输出千分比（`0..=1000`）。
    pub fn effective_output_permille(&self) -> u64 {
        u64::from(100u8.saturating_sub(self.insertion_pct)) * 10
    }

    /// 当前插入度对应的燃耗速率千分比（`0..=1000`），与有效输出系数一致。
    pub fn burnup_rate_permille(&self) -> u64 {
        self.effective_output_permille()
    }

    /// 按当前燃耗自动调整插入度：达到目标燃耗后全插入，否则维持当前设定。
    /// 返回是否发生了收棒动作。
    pub fn apply_burnup_target(&mut self, current_burnup_pct: u8) -> bool {
        if current_burnup_pct >= self.target_burnup_pct && self.insertion_pct < 100 {
            self.insertion_pct = 100;
            return true;
        }
        false
    }
}

/// 自动安全停堆阈值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafetyThresholds {
    /// 最低冷却液余量（毫升），低于该值触发停堆。
    pub min_coolant_ml: u64,
    /// 高温告警线（毫热），达到该值发出告警但暂不停堆。
    pub warn_temp_mheat: i64,
    /// 紧急停堆温度线（毫热），达到该值触发停堆。
    pub scram_temp_mheat: i64,
    /// 核废料输出槽上限，已用槽数达到或超过该值触发停堆。
    pub max_waste_slots: u64,
}

/// 默认安全阈值：与堆壳容量（60% 告警、80% 停堆）对齐。
pub const DEFAULT_THRESHOLDS: SafetyThresholds = SafetyThresholds {
    min_coolant_ml: 1_000,
    warn_temp_mheat: SHELL_CAPACITY_MHEAT * 3 / 5,
    scram_temp_mheat: SHELL_CAPACITY_MHEAT * 4 / 5,
    max_waste_slots: 16,
};

/// 单次安全评估输入快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafetyInputs {
    /// 当前冷却液余量（毫升）。
    pub coolant_ml: u64,
    /// 当前堆壳热量/温度读数（毫热）。
    pub temp_mheat: i64,
    /// 当前核废料已占槽数。
    pub waste_used_slots: u64,
    /// 当前燃料棒平均燃耗百分比（`0..=100`）。
    pub current_burnup_pct: u8,
}

/// 紧急停堆触发原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScramReason {
    /// 冷却液不足。
    LowCoolant,
    /// 堆温逼近或超过危险阈值。
    OverTemperature,
    /// 核废料槽已满。
    WasteFull,
}

/// 安全告警状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SafetyAlarm {
    /// 运行正常。
    Normal,
    /// 高温预警，尚未停堆。
    WarningHighTemp,
    /// 已触发自动紧急停堆。
    Scram(ScramReason),
}

/// 单次安全评估结果，供模拟层和界面状态提示使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafetyReport {
    /// 当前是否处于停堆锁定状态。
    pub scrammed: bool,
    /// 主告警状态。
    pub alarm: SafetyAlarm,
    /// 冷却液不足标志。
    pub low_coolant: bool,
    /// 超温标志。
    pub over_temp: bool,
    /// 废料槽满标志。
    pub waste_full: bool,
    /// 控制器建议并已应用的控制棒插入度（`0..=100`）。
    pub applied_insertion_pct: u8,
    /// 有效输出千分比（`0..=1000`）。
    pub effective_output_permille: u64,
    /// 是否已达到目标燃耗。
    pub burnup_target_reached: bool,
}

/// 自动安全停堆控制器。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SafetyController {
    /// 控制棒配置。
    pub rod: RodControl,
    /// 安全阈值。
    pub thresholds: SafetyThresholds,
    scrammed: bool,
    last_alarm: SafetyAlarm,
}

impl SafetyController {
    /// 创建处于正常运行状态的安全控制器。
    pub const fn new(rod: RodControl, thresholds: SafetyThresholds) -> Self {
        Self {
            rod,
            thresholds,
            scrammed: false,
            last_alarm: SafetyAlarm::Normal,
        }
    }

    /// 是否处于紧急停堆锁定状态。
    pub const fn is_scrammed(&self) -> bool {
        self.scrammed
    }

    /// 最近一次评估产生的告警状态。
    pub const fn last_alarm(&self) -> SafetyAlarm {
        self.last_alarm
    }

    /// 根据当前工况评估是否需要告警或自动紧急停堆，并更新控制棒插入度。
    pub fn evaluate(&mut self, input: SafetyInputs) -> SafetyReport {
        let low_coolant = input.coolant_ml < self.thresholds.min_coolant_ml;
        let over_temp = input.temp_mheat >= self.thresholds.scram_temp_mheat;
        let waste_full = input.waste_used_slots >= self.thresholds.max_waste_slots;
        let burnup_target_reached = input.current_burnup_pct >= self.rod.target_burnup_pct;

        let primary_trip = if low_coolant {
            Some(ScramReason::LowCoolant)
        } else if over_temp {
            Some(ScramReason::OverTemperature)
        } else if waste_full {
            Some(ScramReason::WasteFull)
        } else {
            None
        };

        if let Some(reason) = primary_trip {
            self.scrammed = true;
            self.rod.insertion_pct = 100;
            self.last_alarm = SafetyAlarm::Scram(reason);
        } else if self.scrammed {
            self.rod.insertion_pct = 100;
        } else if burnup_target_reached {
            self.rod.apply_burnup_target(input.current_burnup_pct);
            self.last_alarm = if input.temp_mheat >= self.thresholds.warn_temp_mheat {
                SafetyAlarm::WarningHighTemp
            } else {
                SafetyAlarm::Normal
            };
        } else if input.temp_mheat >= self.thresholds.warn_temp_mheat {
            self.last_alarm = SafetyAlarm::WarningHighTemp;
        } else {
            self.last_alarm = SafetyAlarm::Normal;
        }

        SafetyReport {
            scrammed: self.scrammed,
            alarm: self.last_alarm,
            low_coolant,
            over_temp,
            waste_full,
            applied_insertion_pct: self.rod.insertion_pct,
            effective_output_permille: if self.scrammed {
                0
            } else {
                self.rod.effective_output_permille()
            },
            burnup_target_reached,
        }
    }

    /// 仅在所有工况恢复安全范围后解除停堆并设定恢复插入度。
    pub fn reset(
        &mut self,
        input: SafetyInputs,
        resume_insertion_pct: u8,
    ) -> Result<(), SafetyError> {
        if resume_insertion_pct > 100 {
            return Err(SafetyError::PercentageOutOfRange);
        }
        let safe = input.coolant_ml >= self.thresholds.min_coolant_ml
            && input.temp_mheat < self.thresholds.warn_temp_mheat
            && input.waste_used_slots < self.thresholds.max_waste_slots;
        if !safe {
            return Err(SafetyError::UnsafeToReset);
        }
        self.scrammed = false;
        self.rod.insertion_pct = resume_insertion_pct;
        self.last_alarm = SafetyAlarm::Normal;
        Ok(())
    }

    /// 返回面向界面的简短中文告警文本。
    pub const fn alarm_text(&self) -> &'static str {
        match self.last_alarm {
            SafetyAlarm::Normal => "运行正常",
            SafetyAlarm::WarningHighTemp => "告警：堆温偏高，建议插入控制棒或加强冷却",
            SafetyAlarm::Scram(ScramReason::LowCoolant) => "紧急停堆：冷却液不足",
            SafetyAlarm::Scram(ScramReason::OverTemperature) => "紧急停堆：堆温达到危险阈值",
            SafetyAlarm::Scram(ScramReason::WasteFull) => "紧急停堆：核废料槽已满",
        }
    }
}
