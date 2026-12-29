//! 跨时代渐进机动阶梯：提速/跳高 → 滑翔/短悬停 → 稳定飞行/夜视/极端环境免疫。

/// 跨时代机动能力阶梯。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MobilityEra {
    /// 基准时代：无额外机动增强。
    Baseline = 0,
    /// 强化时代：移速提升与跳高增强。
    Enhanced = 1,
    /// 滑翔时代：可滑翔并支持短时悬停喷气。
    Glider = 2,
    /// 飞行时代：稳定飞行、夜视与极端环境免疫。
    Flight = 3,
}

impl MobilityEra {
    /// 全部机动时代，按进阶顺序排列。
    pub const ALL: [Self; 4] = [Self::Baseline, Self::Enhanced, Self::Glider, Self::Flight];

    /// 由整数时代等级换算（超出最高档时夹紧至 `Flight`）。
    pub const fn from_tier(tier: u8) -> Self {
        match tier {
            0 => Self::Baseline,
            1 => Self::Enhanced,
            2 => Self::Glider,
            _ => Self::Flight,
        }
    }

    /// 返回下一阶梯；已达最高档则返回 `None`。
    pub const fn next(self) -> Option<Self> {
        match self {
            Self::Baseline => Some(Self::Enhanced),
            Self::Enhanced => Some(Self::Glider),
            Self::Glider => Some(Self::Flight),
            Self::Flight => None,
        }
    }
}

/// 某一机动时代对应的能力参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MobilityProfile {
    /// 所属机动时代。
    pub era: MobilityEra,
    /// 移动速度百分比（100 为基准）。
    pub speed_pct: u16,
    /// 跳跃高度百分比（100 为基准）。
    pub jump_pct: u16,
    /// 是否支持空中滑翔。
    pub can_glide: bool,
    /// 短时悬停喷气可持续时长（毫秒）；0 表示不支持悬停。
    pub hover_ms: u32,
    /// 是否支持稳定飞行。
    pub can_stable_flight: bool,
    /// 是否提供夜视能力。
    pub night_vision: bool,
    /// 是否免疫极端环境伤害。
    pub hazard_immune: bool,
    /// 坠落伤害减免百分比（0..=100）。
    pub fall_damage_reduce_pct: u8,
}

/// 查询指定机动时代的纯规则能力参数。
pub const fn mobility_for_era(era: MobilityEra) -> MobilityProfile {
    match era {
        MobilityEra::Baseline => MobilityProfile {
            era,
            speed_pct: 100,
            jump_pct: 100,
            can_glide: false,
            hover_ms: 0,
            can_stable_flight: false,
            night_vision: false,
            hazard_immune: false,
            fall_damage_reduce_pct: 0,
        },
        MobilityEra::Enhanced => MobilityProfile {
            era,
            speed_pct: 125,
            jump_pct: 125,
            can_glide: false,
            hover_ms: 0,
            can_stable_flight: false,
            night_vision: false,
            hazard_immune: false,
            fall_damage_reduce_pct: 25,
        },
        MobilityEra::Glider => MobilityProfile {
            era,
            speed_pct: 140,
            jump_pct: 135,
            can_glide: true,
            hover_ms: 2_500,
            can_stable_flight: false,
            night_vision: false,
            hazard_immune: false,
            fall_damage_reduce_pct: 75,
        },
        MobilityEra::Flight => MobilityProfile {
            era,
            speed_pct: 160,
            jump_pct: 150,
            can_glide: true,
            hover_ms: 8_000,
            can_stable_flight: true,
            night_vision: true,
            hazard_immune: true,
            fall_damage_reduce_pct: 100,
        },
    }
}
