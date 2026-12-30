//! 难度和打法的数值。都是游戏手感的暂定值。

/// 难度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skill {
    /// 新手：测距误差大，修正慢，各炮自己打，走直线。
    Recruit,
    /// 熟练。
    Regular,
    /// 老手：修正快，齐射，走蛇形，抢占对手船头。
    Veteran,
}

/// 打法。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// 战列：中距离横过舷侧对射。
    Line,
    /// 突击：贴到近距离。
    Charger,
    /// 游击：远距离拉扯，对手一靠近就走。
    Skirmisher,
}

/// 一位敌舰舰长。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Profile {
    /// 难度。
    pub skill: Skill,
    /// 打法。
    pub style: Style,
}

/// 难度对应的数值。
#[derive(Clone, Copy)]
pub(crate) struct SkillSpec {
    /// 开战时的俯仰误差上限（毫度），也就是测距不准。
    pub range_error: f64,
    /// 开战时的方向误差上限（毫度）。
    pub across_error: f64,
    /// 每轮落点改掉多少偏差。
    pub correction: f64,
    /// 每发弹在两个方向上的散布（毫度）。
    pub scatter: f64,
    /// 齐射最多等多久；0 表示各炮自己打。
    pub salvo_wait_ms: u64,
    /// 蛇形偏航的幅度（毫度）。
    pub weave: i32,
    /// 是否抢占对手船头。
    pub crosses_bow: bool,
}

impl Skill {
    pub(crate) const fn spec(self) -> SkillSpec {
        match self {
            Self::Recruit => SkillSpec {
                range_error: 5000.0,
                across_error: 8000.0,
                correction: 0.25,
                scatter: 900.0,
                salvo_wait_ms: 0,
                weave: 0,
                crosses_bow: false,
            },
            Self::Regular => SkillSpec {
                range_error: 3500.0,
                across_error: 5000.0,
                correction: 0.4,
                scatter: 500.0,
                salvo_wait_ms: 3000,
                weave: 6_000,
                crosses_bow: false,
            },
            Self::Veteran => SkillSpec {
                range_error: 2500.0,
                across_error: 3500.0,
                correction: 0.55,
                scatter: 250.0,
                salvo_wait_ms: 5000,
                weave: 12_000,
                crosses_bow: true,
            },
        }
    }
}

impl Style {
    /// 想保持的距离（格）。
    pub(crate) const fn range(self) -> f64 {
        match self {
            Self::Line => 220.0,
            Self::Charger => 110.0,
            Self::Skirmisher => 340.0,
        }
    }

    /// 浸水到多少就撤。
    pub(crate) const fn withdraw_at(self) -> f64 {
        match self {
            Self::Line => 0.45,
            Self::Charger => 0.6,
            Self::Skirmisher => 0.3,
        }
    }
}
