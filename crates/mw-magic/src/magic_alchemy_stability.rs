//! 炼金/注魔多方块的综合稳定度评估、科技稳定器规格与失稳风险分级。
//!
//! 全部使用整数运算，无随机与墙钟；在底座对称稳定度之上叠加已供电科技稳定器的压制值。

use crate::infusion::{stability, Stability, MAX_SIDE};

/// 轻度失稳的最大缺口值。
pub const MILD_DEFICIT_MAX: i32 = 15;
/// 高度失稳的最大缺口值；超过此值进入危急失稳。
pub const HIGH_DEFICIT_MAX: i32 = 30;
/// 一级科技稳定器在供电时提供的稳定度压制。
pub const STABILIZER_T1_BONUS: i32 = 15;
/// 二级科技稳定器在供电时提供的稳定度压制。
pub const STABILIZER_T2_BONUS: i32 = 30;
/// 一级科技稳定器的功耗（能每秒）。
pub const STABILIZER_T1_POWER: u64 = 40;
/// 二级科技稳定器的功耗（能每秒）。
pub const STABILIZER_T2_POWER: u64 = 90;

/// 阵型失稳风险等级，供界面展示与启动/中止判定共用。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InstabilityRisk {
    /// 稳定度达标，无失稳缺口。
    Stable,
    /// 轻度失稳：缺口 1..=15，可继续但提示风险。
    Mild,
    /// 高度失稳：缺口 16..=30，建议补对称或加稳定器。
    High,
    /// 危急失稳：缺口 > 30，禁止启动；运行中跌入则触发中止与回滚。
    Critical,
}

impl InstabilityRisk {
    /// 由稳定度缺口映射风险等级。
    pub fn from_deficit(deficit: i32) -> InstabilityRisk {
        if deficit <= 0 {
            InstabilityRisk::Stable
        } else if deficit <= MILD_DEFICIT_MAX {
            InstabilityRisk::Mild
        } else if deficit <= HIGH_DEFICIT_MAX {
            InstabilityRisk::High
        } else {
            InstabilityRisk::Critical
        }
    }

    /// 数值严重度（0 = 稳定，3 = 危急）。
    pub fn severity(self) -> u8 {
        self as u8
    }

    /// 是否达到阻断启动或触发中止的阈值。
    pub fn is_blocked(self) -> bool {
        matches!(self, InstabilityRisk::Critical)
    }

    /// 面向玩家的中文风险标签。
    pub fn label(self) -> &'static str {
        match self {
            InstabilityRisk::Stable => "稳定",
            InstabilityRisk::Mild => "轻度失稳",
            InstabilityRisk::High => "高度失稳",
            InstabilityRisk::Critical => "危急失稳",
        }
    }
}

/// 科技稳定器规格：供电时提供确定性的稳定度压制。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StabilizerSpec {
    /// 稳定器档位（1 或 2）。
    pub tier: u8,
    /// 稳定器功耗（能每秒）。
    pub power_per_s: u64,
    /// 供电时提供的稳定度压制值。
    pub suppression: i32,
}

impl StabilizerSpec {
    /// 按档位获取稳定器规格；无效档位返回 `None`。
    pub fn for_tier(tier: u8) -> Option<StabilizerSpec> {
        match tier {
            1 => Some(StabilizerSpec {
                tier: 1,
                power_per_s: STABILIZER_T1_POWER,
                suppression: STABILIZER_T1_BONUS,
            }),
            2 => Some(StabilizerSpec {
                tier: 2,
                power_per_s: STABILIZER_T2_POWER,
                suppression: STABILIZER_T2_BONUS,
            }),
            _ => None,
        }
    }

    /// 汇总已供电稳定器的总压制值；未供电单元不贡献。
    pub fn total_suppression(units: &[(StabilizerSpec, bool)]) -> i32 {
        units
            .iter()
            .filter_map(|(spec, powered)| powered.then_some(spec.suppression))
            .sum()
    }
}

/// 多方块综合稳定度评估结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiblockStability {
    /// 仅由副底座对称性算出的基础稳定度。
    pub base: Stability,
    /// 科技稳定器提供的额外压制值。
    pub stabilizer_bonus: i32,
    /// 综合稳定度（基础 + 稳定器压制）。
    pub effective: i32,
    /// 配方要求稳定度。
    pub required: i32,
    /// 距离达标的缺口，达标时为 0。
    pub deficit: i32,
    /// 对应失稳风险等级。
    pub risk: InstabilityRisk,
    /// 未配对的副底座序号（1 起）。
    pub unpaired: Vec<usize>,
}

impl MultiblockStability {
    /// 综合稳定度是否已达标。
    pub fn ok(&self) -> bool {
        self.deficit == 0
    }
}

/// 计算多方块综合稳定度与失稳风险等级。
pub fn evaluate_stability(
    side: &[Option<&str>; MAX_SIDE],
    required: i32,
    stabilizer_bonus: i32,
) -> MultiblockStability {
    let base = stability(side, required);
    let bonus = stabilizer_bonus.max(0);
    let effective = base.value + bonus;
    let deficit = (required - effective).max(0);
    let risk = InstabilityRisk::from_deficit(deficit);
    let unpaired = base.unpaired.clone();
    MultiblockStability {
        base,
        stabilizer_bonus: bonus,
        effective,
        required,
        deficit,
        risk,
        unpaired,
    }
}
