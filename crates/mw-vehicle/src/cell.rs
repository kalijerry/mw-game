//! 载具的一格：质量、耐撞程度和它提供的力。
//!
//! 单位：长度一格，时间一秒，质量以“一格水”为 1。

/// 格坐标，载具自己的静止格子。前方是 -z，右方是 +x，上方是 +y。
pub type Cell3 = [i32; 3];

/// 六个朝向，顺序与 [`DIRS`] 一致。
pub const DIRS: [Cell3; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

/// 一格除了重量之外还做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// 普通方块，只有重量和外形。
    Block,
    /// 车轮，带悬挂。在质心前方的轮子会转向。
    Wheel,
    /// 发动机，给车轮和螺旋桨供力。
    Engine,
    /// 电动机，和发动机一样出力，但要供电，见 [`crate::World::energize`]。
    Motor,
    /// 螺旋桨，推力沿 [`DIRS`] 的这个方向。
    Propeller(u8),
    /// 水平翼面，产生升力；靠外的随滚转偏，靠后的随俯仰偏。
    Wing,
    /// 竖直舵面，随转向偏。在水里也有用。
    Fin,
    /// 气囊布。布围住的密闭空间是气室。
    Envelope,
    /// 加热器。有它气室才有升力。
    Burner,
    /// 陀螺仪，把机身往水平方向扶。
    Gyro,
    /// 默认关闭的水密外舱口，开合只切换孔口流量，不破坏舱室拓扑。
    Hatch,
    /// 一格容积的刚性水密压载舱，按实际充水量增加质量。
    Ballast,
    /// 压载泵，由 [`crate::World::supply_pumps`] 供电。
    Pump,
}

/// 载具里的一格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// 质量。
    pub mass: f32,
    /// 单个接触点一步内受到多大冲量才碎。
    pub toughness: f32,
    /// 是否参与碰撞并挡水。
    pub solid: bool,
    /// 几何外形体积分数（`0.0..=1.0`），决定有效排水体积与局部自转惯量缩放。
    pub volume_fraction: f32,
    /// 外形寄生阻力系数 `C_D`（≥ 0）。
    pub drag_coeff: f32,
    /// 是否水密（参与舱室与气囊封闭判定）。
    pub watertight: bool,
    /// 部件。
    pub part: Part,
    /// 比同样一格钢板省下的质量；普通方块是零。见 [`crate::draw_factor`]。
    pub saved: f32,
}

impl Cell {
    /// 只有重量和外形的实心方块（默认满体积分数 `1.0`、阻力系数 `1.05`、水密）。
    #[must_use]
    pub const fn block(mass: f32, toughness: f32) -> Self {
        Self::part(mass, toughness, Part::Block)
    }

    /// 带功能的方块。车轮不参与方块碰撞，由悬挂接触地面。
    #[must_use]
    pub const fn part(mass: f32, toughness: f32, part: Part) -> Self {
        let (volume_fraction, drag_coeff, watertight) = match part {
            Part::Envelope => (0.10, 1.20, true),
            Part::Wing | Part::Fin => (0.15, 0.80, false),
            Part::Propeller(_) => (0.20, 0.60, false),
            Part::Wheel => (0.60, 0.90, false),
            Part::Block
            | Part::Engine
            | Part::Motor
            | Part::Burner
            | Part::Gyro
            | Part::Hatch
            | Part::Ballast
            | Part::Pump => (1.0, 1.05, true),
        };
        Self {
            mass,
            toughness,
            solid: !matches!(part, Part::Wheel | Part::Propeller(_)),
            volume_fraction,
            drag_coeff,
            watertight,
            part,
            saved: 0.0,
        }
    }

    /// 记成轻蒙皮：比钢板轻出来的那部分记作省下的质量。
    #[must_use]
    pub const fn lightweight(mut self) -> Self {
        self.saved = if self.mass < crate::STEEL_MASS {
            crate::STEEL_MASS - self.mass
        } else {
            0.0
        };
        self
    }

    /// 设置外形体积分数（`0.0..=1.0`）、阻力系数与水密性。
    #[must_use]
    pub const fn with_physics(
        mut self,
        volume_fraction: f32,
        drag_coeff: f32,
        watertight: bool,
    ) -> Self {
        self.volume_fraction = volume_fraction;
        self.drag_coeff = drag_coeff;
        self.watertight = watertight;
        self
    }

    /// 校验该格的质量、耐撞、体积分数与阻力系数是否位于求解器允许区间。
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.mass.is_finite()
            && (0.0..1e4).contains(&self.mass)
            && self.toughness >= 0.0
            && self.volume_fraction.is_finite()
            && (0.0..=1.0).contains(&self.volume_fraction)
            && self.drag_coeff.is_finite()
            && self.drag_coeff >= 0.0
    }
}
