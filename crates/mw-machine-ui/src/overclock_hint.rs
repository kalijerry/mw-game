//! 分级超频与热容提示计算器。
//!
//! 直接复用 [`mw_machine::industry_materials_8`] 中的确定性超频规则，
//! 保证界面显示的档位差、能耗倍率与预计工时和模拟严格一致。

use mw_machine::industry_materials_8::{compute_overclock, extra_stations, OverclockPlan};

/// 超频工作模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverclockMode {
    /// 未超频：驱动档位不高于设备档位，1× 工时与 1× 能耗。
    Standard,
    /// 等比超频：速度与能耗按同一比例放大，单批总能耗保持 100%。
    Proportional,
    /// 有损超频：能耗倍率高于速度倍率，单批总能耗随档位差上升。
    Lossy,
}

impl OverclockMode {
    /// 返回用于界面显示的中文模式名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Standard => "标准",
            Self::Proportional => "等比超频",
            Self::Lossy => "有损超频",
        }
    }
}

/// 机器热容预算与散热冗余参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThermalBudget {
    /// 设备可用热容上限。
    pub heat_capacity: u32,
    /// 每提升一档超频产生的新增温升负荷。
    pub heat_per_step: u32,
    /// 当前环境或冷却回路提供的额外散热冗余。
    pub ambient_margin: u32,
}

impl ThermalBudget {
    /// 计算 `extra_tiers` 档超频后的剩余热容余量；负值表示超出热容上限。
    pub fn margin_after(self, extra_tiers: u8) -> i64 {
        let total_cap = i64::from(self.heat_capacity) + i64::from(self.ambient_margin);
        let load = i64::from(extra_tiers) * i64::from(self.heat_per_step);
        total_cap - load
    }

    /// 判断热容预算是否足以支撑 `extra_tiers` 档超频。
    pub fn supports(self, extra_tiers: u8) -> bool {
        self.margin_after(extra_tiers) >= 0
    }
}

/// 机器窗口中展示的分级超频与热容提示快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverclockHint {
    /// 驱动件档位。
    pub drive_tier: u8,
    /// 机器本体档位。
    pub device_level: u8,
    /// 生效的档位差（已按模拟上限钳制）。
    pub extra_tiers: u8,
    /// 当前超频模式。
    pub mode: OverclockMode,
    /// 与模拟一致的倍率计划。
    pub plan: OverclockPlan,
    /// 基准单批工时（毫秒）。
    pub base_duration_ms: u64,
    /// 预计单批工时（毫秒）。
    pub estimated_duration_ms: u64,
    /// 基准单批功率。
    pub base_power: u64,
    /// 预计单批功率。
    pub estimated_power: u64,
    /// 单批总能耗相对基准的百分比（`100` 表示无额外能耗损失）。
    pub energy_ratio_percent: u32,
    /// 热容是否满足要求；未提供热容参数时默认为 `true`。
    pub thermal_ok: bool,
    /// 剩余热容余量；未提供热容参数时为 `None`。
    pub thermal_margin: Option<i64>,
    /// 控制板档位差可提供的额外平行工位数量。
    pub extra_parallel_stations: u8,
}

impl OverclockHint {
    /// 生成简洁的单行中文提示文本。
    pub fn summary(&self) -> String {
        let secs = format!("{:.2}s", self.estimated_duration_ms as f64 / 1000.0);
        let thermal = match self.thermal_margin {
            Some(m) if self.thermal_ok => format!("热容余量 +{m}"),
            Some(m) => format!("热容超载 {m}"),
            None => "未启用热容约束".to_owned(),
        };
        format!(
            "{}（+{} 档）· 速度 {}% · 能耗倍率 {}% · 单批能耗 {}% · 预计工时 {secs} · {thermal}",
            self.mode.label(),
            self.extra_tiers,
            self.plan.speed_percent,
            self.plan.power_percent,
            self.energy_ratio_percent,
        )
    }
}

fn build_hint(
    drive_tier: u8,
    device_level: u8,
    plan: OverclockPlan,
    base_duration_ms: u64,
    base_power: u64,
    thermal: Option<ThermalBudget>,
) -> OverclockHint {
    let mode = if !plan.unlocked {
        OverclockMode::Standard
    } else if plan.power_percent > plan.speed_percent {
        OverclockMode::Lossy
    } else {
        OverclockMode::Proportional
    };
    let speed = u128::from(plan.speed_percent.max(1));
    let energy_ratio_percent =
        ((u128::from(plan.power_percent) * 100).div_ceil(speed)).min(u128::from(u32::MAX)) as u32;
    let (thermal_ok, thermal_margin) = match thermal {
        Some(b) => (
            b.supports(plan.extra_tiers),
            Some(b.margin_after(plan.extra_tiers)),
        ),
        None => (true, None),
    };
    OverclockHint {
        drive_tier,
        device_level,
        extra_tiers: plan.extra_tiers,
        mode,
        plan,
        base_duration_ms,
        estimated_duration_ms: plan.scale_duration_ms(base_duration_ms),
        base_power,
        estimated_power: plan.scale_power(base_power),
        energy_ratio_percent,
        thermal_ok,
        thermal_margin,
        extra_parallel_stations: extra_stations(drive_tier, device_level),
    }
}

/// 计算与 [`compute_overclock`] 严格一致的分级超频提示（默认有损超频规则）。
pub fn compute_overclock_hint(
    drive_tier: u8,
    device_level: u8,
    base_duration_ms: u64,
    base_power: u64,
    thermal: Option<ThermalBudget>,
) -> OverclockHint {
    let plan = compute_overclock(drive_tier, device_level);
    build_hint(
        drive_tier,
        device_level,
        plan,
        base_duration_ms,
        base_power,
        thermal,
    )
}

/// 计算等比超频提示（速度与能耗同比例增长，单批总能耗保持 100%）。
pub fn compute_proportional_hint(
    drive_tier: u8,
    device_level: u8,
    base_duration_ms: u64,
    base_power: u64,
    thermal: Option<ThermalBudget>,
) -> OverclockHint {
    let base_plan = compute_overclock(drive_tier, device_level);
    let plan = if base_plan.unlocked {
        OverclockPlan {
            power_percent: base_plan.speed_percent,
            ..base_plan
        }
    } else {
        base_plan
    };
    build_hint(
        drive_tier,
        device_level,
        plan,
        base_duration_ms,
        base_power,
        thermal,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_mode_when_drive_not_above_device() {
        let hint = compute_overclock_hint(2, 3, 2_000, 120, None);
        assert_eq!(hint.mode, OverclockMode::Standard);
        assert_eq!(hint.extra_tiers, 0);
        assert_eq!(hint.estimated_duration_ms, 2_000);
        assert_eq!(hint.estimated_power, 120);
        assert_eq!(hint.energy_ratio_percent, 100);
        assert_eq!(hint.extra_parallel_stations, 0);
    }

    #[test]
    fn lossy_mode_matches_simulation_compute_overclock() {
        for (drive, device) in [(2, 1), (4, 2), (7, 3)] {
            let plan = compute_overclock(drive, device);
            let hint = compute_overclock_hint(drive, device, 3_000, 200, None);
            assert_eq!(hint.mode, OverclockMode::Lossy);
            assert_eq!(hint.plan, plan);
            assert_eq!(hint.estimated_duration_ms, plan.scale_duration_ms(3_000));
            assert_eq!(hint.estimated_power, plan.scale_power(200));
            assert!(hint.energy_ratio_percent > 100);
            assert!(hint.summary().contains("有损超频"));
        }
    }

    #[test]
    fn proportional_mode_keeps_energy_ratio_at_100() {
        let hint = compute_proportional_hint(5, 2, 1_000, 100, None);
        assert_eq!(hint.mode, OverclockMode::Proportional);
        assert_eq!(hint.extra_tiers, 3);
        assert_eq!(hint.plan.speed_percent, 250);
        assert_eq!(hint.plan.power_percent, 250);
        assert_eq!(hint.energy_ratio_percent, 100);
        assert!(hint.summary().contains("等比超频"));
    }

    #[test]
    fn thermal_budget_detects_overload_and_margin() {
        let budget = ThermalBudget {
            heat_capacity: 100,
            heat_per_step: 45,
            ambient_margin: 10,
        };
        let ok = compute_overclock_hint(3, 1, 1_000, 50, Some(budget));
        assert!(ok.thermal_ok);
        assert_eq!(ok.thermal_margin, Some(20));

        let hot = compute_overclock_hint(5, 2, 1_000, 50, Some(budget));
        assert!(!hot.thermal_ok);
        assert_eq!(hot.thermal_margin, Some(-25));
        assert!(hot.summary().contains("热容超载"));
    }
}
