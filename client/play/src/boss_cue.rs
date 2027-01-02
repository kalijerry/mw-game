//! 多招式首领前摇与闪避窗口提示快照。
//!
//! 将战斗层的首领招式状态整理为前端可直接展示的读秒、招式名键与安全闪避建议，
//! 不修改 `mw-combat` 的判定规则。

/// 首领攻击招式类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossMovePattern {
    /// 横向擦地挥击。
    GroundSweep,
    /// 钩索拉扯。
    HookPull,
    /// 高空俯冲砸地。
    DiveSlam,
    /// 环形震荡波。
    Shockwave,
}

impl BossMovePattern {
    /// 招式名称键。
    #[must_use]
    pub const fn name_key(self) -> &'static str {
        match self {
            Self::GroundSweep => "boss.move.ground_sweep",
            Self::HookPull => "boss.move.hook_pull",
            Self::DiveSlam => "boss.move.dive_slam",
            Self::Shockwave => "boss.move.shockwave",
        }
    }

    /// 针对该招式的闪避提示。
    #[must_use]
    pub const fn dodge_hint(self) -> &'static str {
        match self {
            Self::GroundSweep => "跳跃越过或后撤拉距",
            Self::HookPull => "横向闪避或举盾格挡",
            Self::DiveSlam => "看落点圈横向脱离",
            Self::Shockwave => "跳起或退至外环",
        }
    }
}

/// 招式执行阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BossTelegraphPhase {
    /// 前摇蓄力（可预判闪避）。
    Windup,
    /// 判定生效。
    Active,
    /// 后摇硬直（安全输出窗口）。
    Recover,
}

/// 首领招式提示快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossCueView {
    /// 招式类型。
    pub pattern: BossMovePattern,
    /// 当前阶段。
    pub phase: BossTelegraphPhase,
    /// 当前阶段剩余毫秒。
    pub remaining_ms: u64,
    /// 是否处于推荐闪避窗口。
    pub dodge_now: bool,
    /// 精简闪避提示。
    pub dodge_hint: &'static str,
}

/// 由招式总时长与已过时间构建首领提示快照。
#[must_use]
pub fn build_boss_cue(
    pattern: BossMovePattern,
    elapsed_ms: u64,
    windup_ms: u64,
    active_ms: u64,
    recover_ms: u64,
) -> Option<BossCueView> {
    let total = windup_ms
        .saturating_add(active_ms)
        .saturating_add(recover_ms);
    if total == 0 || elapsed_ms >= total {
        return None;
    }
    let (phase, remaining_ms, dodge_now) = if elapsed_ms < windup_ms {
        let rem = windup_ms - elapsed_ms;
        (BossTelegraphPhase::Windup, rem, rem <= 400)
    } else if elapsed_ms < windup_ms.saturating_add(active_ms) {
        let rem = windup_ms.saturating_add(active_ms) - elapsed_ms;
        (BossTelegraphPhase::Active, rem, true)
    } else {
        (BossTelegraphPhase::Recover, total - elapsed_ms, false)
    };
    Some(BossCueView {
        pattern,
        phase,
        remaining_ms,
        dodge_now,
        dodge_hint: pattern.dodge_hint(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boss_cue_transitions_windup_active_recover() {
        let w = build_boss_cue(BossMovePattern::DiveSlam, 700, 1000, 300, 800).unwrap();
        assert_eq!(w.phase, BossTelegraphPhase::Windup);
        assert_eq!(w.remaining_ms, 300);
        assert!(w.dodge_now);

        let a = build_boss_cue(BossMovePattern::HookPull, 1100, 1000, 300, 800).unwrap();
        assert_eq!(a.phase, BossTelegraphPhase::Active);
        assert!(a.dodge_now);

        let r = build_boss_cue(BossMovePattern::Shockwave, 1500, 1000, 300, 800).unwrap();
        assert_eq!(r.phase, BossTelegraphPhase::Recover);
        assert!(!r.dodge_now);

        assert!(build_boss_cue(BossMovePattern::GroundSweep, 2200, 1000, 300, 800).is_none());
    }
}
