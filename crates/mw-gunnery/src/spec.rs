//! 口径与弹药的数值。都是游戏手感的暂定值。

use mw_armor::shell::ShellKind;

/// 每秒的固定步数。
pub const STEP_HZ: u32 = 120;

/// 炮弹最长飞行步数（60 秒），超过即作废。
pub const MAX_LIFE_STEPS: u32 = 60 * STEP_HZ;

/// 口径档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Caliber {
    /// 轻炮：转得快、装得快、打得浅。
    Light,
    /// 重炮：慢，但能打穿厚板。
    Heavy,
}

/// 弹种。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ammo {
    /// 穿甲弹。
    Ap,
    /// 高爆弹。
    He,
}

/// 一发弹药的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Round {
    /// 口径。
    pub caliber: Caliber,
    /// 弹种。
    pub ammo: Ammo,
}

/// 一档口径的炮塔数值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaliberSpec {
    /// 炮管最少节数。
    pub min_barrel: u32,
    /// 炮管最多节数。
    pub max_barrel: u32,
    /// 初速基数（格每秒）。
    pub base_speed: f64,
    /// 每节炮管增加的初速。
    pub speed_per_barrel: f64,
    /// 没有炮管负担时每步回转的毫度。
    pub base_traverse: i32,
    /// 每节炮管让回转每步慢多少毫度。
    pub traverse_per_barrel: i32,
    /// 每步俯仰的毫度。
    pub elevate: i32,
    /// 回转范围：相对朝向左右各多少毫度。
    pub half_arc: i32,
    /// 最低仰角（毫度）。
    pub min_pitch: i32,
    /// 最高仰角（毫度）。
    pub max_pitch: i32,
    /// 装填步数。
    pub reload_steps: u32,
    /// 空气阻力：每秒损失的速度比例。
    pub drag: f64,
}

/// 命中时交给装甲规则的数值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShellSpec {
    /// 按 `reference_speed` 命中时的侵彻能力（格等效厚度）。
    pub penetration: f32,
    /// 冲量幅值。
    pub impulse: f32,
    /// 爆炸半径（格）。
    pub blast_radius: f32,
    /// 接触持续时间（秒）。
    pub contact_s: f32,
    /// 入水后还能走多少格；0 表示触水即炸。
    pub water_range: f64,
    /// 穿甲弹按撞击速度相对它折算侵彻和冲量；高爆弹为 `None`。
    pub reference_speed: Option<f64>,
}

impl Caliber {
    /// 这一档的炮塔数值。
    #[must_use]
    pub const fn spec(self) -> CaliberSpec {
        match self {
            Self::Light => CaliberSpec {
                min_barrel: 2,
                max_barrel: 5,
                base_speed: 70.0,
                speed_per_barrel: 5.0,
                base_traverse: 300,
                traverse_per_barrel: 20,
                elevate: 120,
                half_arc: 150_000,
                min_pitch: -8_000,
                max_pitch: 45_000,
                reload_steps: 4 * STEP_HZ,
                drag: 0.02,
            },
            Self::Heavy => CaliberSpec {
                min_barrel: 4,
                max_barrel: 10,
                base_speed: 65.0,
                speed_per_barrel: 4.0,
                base_traverse: 120,
                traverse_per_barrel: 6,
                elevate: 50,
                half_arc: 135_000,
                min_pitch: -5_000,
                max_pitch: 35_000,
                reload_steps: 12 * STEP_HZ,
                drag: 0.01,
            },
        }
    }
}

impl Round {
    /// 这发弹的命中数值。
    #[must_use]
    pub const fn spec(self) -> ShellSpec {
        let (penetration, impulse, blast_radius, contact_s, water_range, reference_speed) =
            match (self.caliber, self.ammo) {
                (Caliber::Light, Ammo::Ap) => (0.8, 20.0, 0.0, 0.008, 4.0, Some(90.0)),
                (Caliber::Light, Ammo::He) => (0.2, 25.0, 1.5, 0.02, 0.0, None),
                (Caliber::Heavy, Ammo::Ap) => (2.4, 70.0, 0.0, 0.012, 8.0, Some(95.0)),
                (Caliber::Heavy, Ammo::He) => (0.5, 90.0, 3.0, 0.03, 0.0, None),
            };
        ShellSpec {
            penetration,
            impulse,
            blast_radius,
            contact_s,
            water_range,
            reference_speed,
        }
    }

    /// 装甲规则里对应的威胁类别。
    #[must_use]
    pub const fn kind(self) -> ShellKind {
        match self.ammo {
            Ammo::Ap => ShellKind::Ap,
            Ammo::He => ShellKind::He,
        }
    }
}
