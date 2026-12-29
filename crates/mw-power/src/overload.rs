//! 电网载流与过载/过压预警等级判定：纯整数计算，无世界依赖。
//!
//! 供电缆、变压器悬停提示与排查视图使用，返回当前档位、负载千分比、余量及预警等级。

use crate::types::Power;

/// 电网线路或变压器的预警等级，按严重度递增。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoadLevel {
    /// 负载在安全范围内。
    Normal,
    /// 接近上限，提示关注。
    Warn,
    /// 高负载临界，建议扩容或分流。
    High,
    /// 当前负载超过额定上限。
    Overload,
    /// 线路运行档位高于额定档位。
    Overvoltage,
}

/// 载流预警阈值配置（千分比）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadThresholds {
    /// 进入 [`LoadLevel::Warn`] 的千分比阈值。
    pub warn_permille: u32,
    /// 进入 [`LoadLevel::High`] 的千分比阈值。
    pub high_permille: u32,
}

impl Default for LoadThresholds {
    fn default() -> Self {
        Self {
            warn_permille: 800,
            high_permille: 950,
        }
    }
}

/// 单条电缆或变压器的载流评估结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineStatus {
    /// 当前所在电网档位。
    pub tier: u8,
    /// 部件额定最高档位。
    pub rated_tier: u8,
    /// 当前负载（单位/秒）。
    pub load: Power,
    /// 额定上限（单位/秒）。
    pub limit: Power,
    /// 负载占上限的千分比；上限为 0 且有负载时记为 `u32::MAX`。
    pub load_permille: u32,
    /// 剩余可用容量（单位/秒），过载时为 0。
    pub headroom: Power,
    /// 综合预警等级。
    pub level: LoadLevel,
}

impl LineStatus {
    /// 是否需要高亮预警（高于 [`LoadLevel::Normal`]）。
    pub fn needs_alert(&self) -> bool {
        self.level > LoadLevel::Normal
    }
}

/// 计算 `load / limit` 的千分比，使用 `u128` 防止乘法溢出。
pub fn load_ratio_permille(load: Power, limit: Power) -> u32 {
    if limit == 0 {
        return if load > 0 { u32::MAX } else { 0 };
    }
    let ratio = u128::from(load) * 1000 / u128::from(limit);
    ratio.min(u128::from(u32::MAX)) as u32
}

/// 评估电缆或线路的当前档位、负载与预警等级。
pub fn inspect_line(
    tier: u8,
    rated_tier: u8,
    load: Power,
    limit: Power,
    thresholds: LoadThresholds,
) -> LineStatus {
    let load_permille = load_ratio_permille(load, limit);
    let headroom = limit.saturating_sub(load);
    let level = if tier > rated_tier {
        LoadLevel::Overvoltage
    } else if load > limit {
        LoadLevel::Overload
    } else if load_permille >= thresholds.high_permille {
        LoadLevel::High
    } else if load_permille >= thresholds.warn_permille {
        LoadLevel::Warn
    } else {
        LoadLevel::Normal
    };
    LineStatus {
        tier,
        rated_tier,
        load,
        limit,
        load_permille,
        headroom,
        level,
    }
}

/// 评估变压器的高压侧档位与吞吐负载。
pub fn inspect_transformer(
    high_tier: u8,
    load: Power,
    limit: Power,
    thresholds: LoadThresholds,
) -> LineStatus {
    inspect_line(high_tier, high_tier, load, limit, thresholds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_all_load_levels() {
        let th = LoadThresholds::default();
        let normal = inspect_line(2, 2, 50, 100, th);
        assert_eq!(normal.level, LoadLevel::Normal);
        assert_eq!(normal.headroom, 50);
        assert!(!normal.needs_alert());

        let warn = inspect_line(2, 2, 80, 100, th);
        assert_eq!(warn.level, LoadLevel::Warn);
        assert_eq!(warn.load_permille, 800);
        assert!(warn.needs_alert());

        let high = inspect_line(2, 2, 95, 100, th);
        assert_eq!(high.level, LoadLevel::High);

        let overload = inspect_line(2, 2, 120, 100, th);
        assert_eq!(overload.level, LoadLevel::Overload);
        assert_eq!(overload.headroom, 0);
        assert_eq!(overload.load_permille, 1200);

        let overvoltage = inspect_line(3, 2, 10, 100, th);
        assert_eq!(overvoltage.level, LoadLevel::Overvoltage);
    }

    #[test]
    fn handles_zero_limit_and_large_power() {
        let th = LoadThresholds::default();
        assert_eq!(inspect_line(1, 1, 0, 0, th).level, LoadLevel::Normal);
        assert_eq!(inspect_line(1, 1, 1, 0, th).level, LoadLevel::Overload);
        assert_eq!(
            inspect_transformer(5, u64::MAX / 2, u64::MAX, th).load_permille,
            499
        );
    }
}
