//! 载具驾驶操作提示与失衡/进水/压载状态 HUD 反馈快照。
//!
//! 仅将载具物理遥测（横纵倾角、稳心高、非主动进水占比、压载水比例、活动舱口与泵功率）
//! 整理为前端可直接渲染的操作提示与告警等级，不修改物理状态。

/// 五类核心玩法载具提示分组。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CraftGuideKind {
    /// 水面小艇。
    Boat,
    /// 热气球。
    Balloon,
    /// 飞艇。
    Airship,
    /// 固定翼飞机。
    Plane,
    /// 潜艇。
    Submarine,
}

impl CraftGuideKind {
    /// 从图纸编号映射到提示分组。
    #[must_use]
    pub fn from_plan_id(id: &str) -> Option<Self> {
        match id {
            "boat" => Some(Self::Boat),
            "balloon" => Some(Self::Balloon),
            "airship" => Some(Self::Airship),
            "plane" => Some(Self::Plane),
            "submarine" => Some(Self::Submarine),
            _ => None,
        }
    }

    /// 驾驶界面展示的精简按键与操作提示。
    #[must_use]
    pub const fn controls_hint(self) -> &'static str {
        match self {
            Self::Boat => "W/S 推力 · A/D 舵向 · 关注船舱进水与横倾",
            Self::Balloon => "空格 加热上升 · Shift 冷却下降 · 顺风微调航向",
            Self::Airship => "W/S 推进 · A/D 舵向 · 空格/Shift 调整气囊升力",
            Self::Plane => "W/S 油门与俯仰 · A/D 滚转转向 · 保持速度与配平",
            Self::Submarine => "W/S 推进 · 空格/Shift 压载升降 · 下潜前闭合舱口",
        }
    }
}

/// 单条驾驶告警。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VehicleAlert {
    /// 横倾角过大（有倾覆风险）。
    HeavyRoll,
    /// 纵倾角过大（失速或扎头风险）。
    HeavyPitch,
    /// 舱室出现非主动进水。
    Flooding,
    /// 舱室进水危急，浮力接近丧失。
    CriticalFlood,
    /// 下潜或航行中水密舱口未关闭。
    HatchOpen,
    /// 压载泵请求功率大于可用功率，已停泵。
    PumpLowPower,
}

impl VehicleAlert {
    /// 稳定的短标识，便于国际化映射与日志断言。
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::HeavyRoll => "vehicle.alert.heavy_roll",
            Self::HeavyPitch => "vehicle.alert.heavy_pitch",
            Self::Flooding => "vehicle.alert.flooding",
            Self::CriticalFlood => "vehicle.alert.critical_flood",
            Self::HatchOpen => "vehicle.alert.hatch_open",
            Self::PumpLowPower => "vehicle.alert.pump_low_power",
        }
    }
}

/// 组装驾驶反馈 HUD 的只读输入。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VehicleHudInput {
    /// 横倾角（度，正右负左）。
    pub roll_deg: f32,
    /// 纵倾角（度，正抬头负低头）。
    pub pitch_deg: f32,
    /// 非主动进水占舱室容积比（`0.0..=1.0`）。
    pub flood_ratio: f32,
    /// 主动压载水占压载容积比（`0.0..=1.0`）。
    pub ballast_ratio: f32,
    /// 是否存在处于开启状态的水密舱口。
    pub any_hatch_open: bool,
    /// 是否处于水下（质心低于静水面）。
    pub submerged: bool,
    /// 本步压载泵请求功率。
    pub pump_requested_power: f32,
    /// 本步压载泵实际使用功率。
    pub pump_used_power: f32,
}

/// 整理后的载具 HUD 反馈快照。
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleHudFeedback {
    /// 当前载具类型。
    pub kind: CraftGuideKind,
    /// 按键与操作提示。
    pub hint: &'static str,
    /// 钳制后的非主动进水占比（`0.0..=1.0`）。
    pub flood_ratio: f32,
    /// 钳制后的压载水占比（`0.0..=1.0`）。
    pub ballast_ratio: f32,
    /// 按严重程度排序的告警列表。
    pub alerts: Vec<VehicleAlert>,
}

const ROLL_WARN_DEG: f32 = 22.0;
const PITCH_WARN_DEG: f32 = 28.0;
const FLOOD_WARN: f32 = 0.08;
const FLOOD_CRITICAL: f32 = 0.45;

/// 从载具状态快照生成操作提示与告警。
#[must_use]
pub fn vehicle_hud_feedback(kind: CraftGuideKind, input: VehicleHudInput) -> VehicleHudFeedback {
    let flood_ratio = clamp01(input.flood_ratio);
    let ballast_ratio = clamp01(input.ballast_ratio);
    let mut alerts = Vec::new();

    if flood_ratio >= FLOOD_CRITICAL {
        alerts.push(VehicleAlert::CriticalFlood);
    } else if flood_ratio >= FLOOD_WARN {
        alerts.push(VehicleAlert::Flooding);
    }
    if input.any_hatch_open && (input.submerged || kind == CraftGuideKind::Submarine) {
        alerts.push(VehicleAlert::HatchOpen);
    }
    if input.pump_requested_power.is_finite()
        && input.pump_requested_power > 0.01
        && input.pump_used_power + 0.01 < input.pump_requested_power
    {
        alerts.push(VehicleAlert::PumpLowPower);
    }
    if input.roll_deg.is_finite() && input.roll_deg.abs() >= ROLL_WARN_DEG {
        alerts.push(VehicleAlert::HeavyRoll);
    }
    if input.pitch_deg.is_finite() && input.pitch_deg.abs() >= PITCH_WARN_DEG {
        alerts.push(VehicleAlert::HeavyPitch);
    }

    VehicleHudFeedback {
        kind,
        hint: kind.controls_hint(),
        flood_ratio,
        ballast_ratio,
        alerts,
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_five_guide_kinds_map_and_hint() {
        let ids = ["boat", "balloon", "airship", "plane", "submarine"];
        for id in ids {
            let kind = CraftGuideKind::from_plan_id(id).expect("mapped");
            let fb = vehicle_hud_feedback(kind, VehicleHudInput::default());
            assert!(!fb.hint.is_empty());
            assert!(fb.alerts.is_empty());
        }
        assert_eq!(CraftGuideKind::from_plan_id("unknown"), None);
    }

    #[test]
    fn submarine_reports_hatch_flood_and_low_power() {
        let fb = vehicle_hud_feedback(
            CraftGuideKind::Submarine,
            VehicleHudInput {
                roll_deg: 25.0,
                pitch_deg: -5.0,
                flood_ratio: 0.52,
                ballast_ratio: 0.75,
                any_hatch_open: true,
                submerged: true,
                pump_requested_power: 2.0,
                pump_used_power: 0.0,
            },
        );
        assert!(fb.alerts.contains(&VehicleAlert::CriticalFlood));
        assert!(fb.alerts.contains(&VehicleAlert::HatchOpen));
        assert!(fb.alerts.contains(&VehicleAlert::PumpLowPower));
        assert!(fb.alerts.contains(&VehicleAlert::HeavyRoll));
        assert!(!fb.alerts.contains(&VehicleAlert::HeavyPitch));
        assert_eq!(fb.ballast_ratio, 0.75);
    }
}
