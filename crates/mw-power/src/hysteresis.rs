//! 储能双阈值迟滞启停控制器：低阈值开启发电、高阈值关闭发电，区间内保持原状态不抖动。
//!
//! 纯整数逻辑，不读世界也不读时钟；所有计算仅依赖传入的储能读数。

use crate::types::Energy;

/// 千分比满分。
pub const PERMILLE_MAX: u64 = 1000;

/// 迟滞控制器的配置错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HysteresisError {
    /// 下阈值高于上阈值。
    LowAboveHigh,
    /// 千分比阈值超过 [`PERMILLE_MAX`]。
    OutOfRange,
}

/// 单次更新后的状态变化。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HysteresisTransition {
    /// 保持上一状态。
    Unchanged,
    /// 由关闭转为开启。
    TurnedOn,
    /// 由开启转为关闭。
    TurnedOff,
}

/// 双阈值锁存的储能启停控制器。
///
/// 语义与 [`crate::power_misc::ThresholdSwitch`] 互补：
/// 储能电量不高于 `low` 时输出 `true`（启动发电机），
/// 不低于 `high` 时输出 `false`（停止发电机），
/// 严格位于 `(low, high)` 区间内时保持上一状态不变，避免频繁启停损耗。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HysteresisController {
    low: u64,
    high: u64,
    running: bool,
}

impl HysteresisController {
    /// 用任意同单位阈值 `low`、`high` 创建控制器；`initial` 为初始启停状态。
    ///
    /// 要求 `low <= high`。
    pub fn new(low: u64, high: u64, initial: bool) -> Result<Self, HysteresisError> {
        if low > high {
            return Err(HysteresisError::LowAboveHigh);
        }
        Ok(Self {
            low,
            high,
            running: initial,
        })
    }

    /// 用千分比阈值（`0..=1000`）创建控制器，默认初始关闭。
    pub fn from_permille(low_permille: u64, high_permille: u64) -> Result<Self, HysteresisError> {
        if low_permille > PERMILLE_MAX || high_permille > PERMILLE_MAX {
            return Err(HysteresisError::OutOfRange);
        }
        Self::new(low_permille, high_permille, false)
    }

    /// 下阈值（小于或等于该值时开启）。
    pub fn low(&self) -> u64 {
        self.low
    }

    /// 上阈值（大于或等于该值时关闭）。
    pub fn high(&self) -> u64 {
        self.high
    }

    /// 当前是否处于开启输出状态。
    pub fn is_running(&self) -> bool {
        self.running
    }

    /// 读数是否严格落在迟滞死区 `(low, high)` 内。
    pub fn in_deadband(&self, reading: u64) -> bool {
        reading > self.low && reading < self.high
    }

    /// 送入一次读数，返回本次状态边沿变化。
    ///
    /// - `reading <= low`：置为开启；
    /// - `reading >= high`：置为关闭；
    /// - `low < reading < high`：保持不变。
    ///
    /// 若 `low == high` 且 `reading == low`，优先开启以确保低电时不失电。
    pub fn update(&mut self, reading: u64) -> HysteresisTransition {
        let prev = self.running;
        if reading <= self.low {
            self.running = true;
        } else if reading >= self.high {
            self.running = false;
        }
        match (prev, self.running) {
            (false, true) => HysteresisTransition::TurnedOn,
            (true, false) => HysteresisTransition::TurnedOff,
            _ => HysteresisTransition::Unchanged,
        }
    }

    /// 按储能当前值 `stored` 与总容量 `capacity` 的千分比更新状态。
    ///
    /// `capacity == 0` 视为空仓（千分比 `0`）。使用 `u128` 中间量避免溢出。
    pub fn update_level(&mut self, stored: Energy, capacity: Energy) -> HysteresisTransition {
        let permille = energy_permille(stored, capacity);
        self.update(permille)
    }

    /// 强制覆写当前锁存状态（用于手动旁路或读档恢复）。
    pub fn force(&mut self, running: bool) {
        self.running = running;
    }
}

/// 计算储能填充千分比（`0..=1000`）。容量为 0 时返回 `0`。
pub fn energy_permille(stored: Energy, capacity: Energy) -> u64 {
    if capacity == 0 {
        return 0;
    }
    let scaled = u128::from(stored) * u128::from(PERMILLE_MAX) / u128::from(capacity);
    scaled.min(u128::from(PERMILLE_MAX)) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_thresholds() {
        assert_eq!(
            HysteresisController::new(80, 20, false),
            Err(HysteresisError::LowAboveHigh)
        );
        assert_eq!(
            HysteresisController::from_permille(200, 1001),
            Err(HysteresisError::OutOfRange)
        );
        assert!(HysteresisController::from_permille(200, 800).is_ok());
    }

    #[test]
    fn holds_state_inside_deadband_without_chatter() {
        let mut ctrl = HysteresisController::from_permille(200, 800).unwrap();
        assert!(!ctrl.is_running());

        // 区间内初始保持关闭
        assert_eq!(ctrl.update(500), HysteresisTransition::Unchanged);
        assert!(!ctrl.is_running());
        assert!(ctrl.in_deadband(500));

        // 触及下限开启
        assert_eq!(ctrl.update(200), HysteresisTransition::TurnedOn);
        assert!(ctrl.is_running());

        // 区间内反复波动保持开启，不抖动
        for reading in [201, 350, 500, 799, 600, 250] {
            assert_eq!(ctrl.update(reading), HysteresisTransition::Unchanged);
            assert!(ctrl.is_running());
        }

        // 触及上限关闭
        assert_eq!(ctrl.update(800), HysteresisTransition::TurnedOff);
        assert!(!ctrl.is_running());

        // 回落到区间内保持关闭
        for reading in [799, 600, 400, 201] {
            assert_eq!(ctrl.update(reading), HysteresisTransition::Unchanged);
            assert!(!ctrl.is_running());
        }

        // 再次低于下限重新开启
        assert_eq!(ctrl.update(150), HysteresisTransition::TurnedOn);
        assert!(ctrl.is_running());
    }

    #[test]
    fn update_level_handles_zero_and_large_capacity() {
        let mut ctrl = HysteresisController::from_permille(250, 750).unwrap();
        assert_eq!(ctrl.update_level(0, 0), HysteresisTransition::TurnedOn);
        let cap = u64::MAX / 2;
        assert_eq!(
            ctrl.update_level(cap / 2, cap),
            HysteresisTransition::Unchanged
        );
        assert_eq!(ctrl.update_level(cap, cap), HysteresisTransition::TurnedOff);
        assert_eq!(energy_permille(10, 5), PERMILLE_MAX);
    }

    #[test]
    fn equal_thresholds_favor_power_on() {
        let mut ctrl = HysteresisController::new(50, 50, false).unwrap();
        assert_eq!(ctrl.update(50), HysteresisTransition::TurnedOn);
        assert!(ctrl.is_running());
        assert_eq!(ctrl.update(51), HysteresisTransition::TurnedOff);
        assert!(!ctrl.is_running());
    }
}
