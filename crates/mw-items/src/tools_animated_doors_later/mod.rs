//! 动画门与信号器件规则：按钮、压力板、门、活板门、栅栏门、布帘与定时器。
//! 大门拼装在 `gate`，感应器、无线拉杆、隐现框与联锁门在 `linked`。
//! 纯逻辑、整数运算，时间一律用游戏毫秒，同样输入得到同样结果。

mod gate;
mod linked;

pub use gate::*;
pub use linked::*;
mod button_pulse_ops;
pub use button_pulse_ops::button_pulse;

/// 站在压力板上的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupant {
    /// 玩家。
    Player,
    /// 敌对生物。
    Hostile,
    /// 动物。
    Animal,
    /// 其他实体（掉落物等）。
    Other,
}

/// 压力板触发对象（`base:ui_plate_trigger`）：只认玩家 / 只认敌对 / 只认动物 / 全部。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlateFilter {
    /// 只认玩家。
    Player,
    /// 只认敌对。
    Hostile,
    /// 只认动物。
    Animal,
    /// 全部。
    All,
}

impl PlateFilter {
    /// 四种选项，按说明列顺序。
    pub const ALL: [PlateFilter; 4] = [
        PlateFilter::Player,
        PlateFilter::Hostile,
        PlateFilter::Animal,
        PlateFilter::All,
    ];

    /// 该选项是否认这个踩板者。
    pub fn accepts(self, who: Occupant) -> bool {
        match self {
            PlateFilter::All => true,
            PlateFilter::Player => who == Occupant::Player,
            PlateFilter::Hostile => who == Occupant::Hostile,
            PlateFilter::Animal => who == Occupant::Animal,
        }
    }
}

/// 木 / 钢两种材质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Material {
    /// 木，t0。
    Wood,
    /// 钢，t2。
    Steel,
}

impl Material {
    /// 档位：木 0、钢 2。
    pub fn tier(self) -> u8 {
        match self {
            Material::Wood => 0,
            Material::Steel => 2,
        }
    }
}

/// 压力板：钢板固定只认玩家，木板默认认全部、可改选项。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PressurePlate {
    /// 材质。
    pub material: Material,
    filter: PlateFilter,
}

impl PressurePlate {
    /// 新板：木板认全部，钢板只认玩家。
    pub fn new(material: Material) -> Self {
        let filter = match material {
            Material::Wood => PlateFilter::All,
            Material::Steel => PlateFilter::Player,
        };
        Self { material, filter }
    }

    /// 当前触发对象。
    pub fn filter(&self) -> PlateFilter {
        self.filter
    }

    /// 改选项；钢板不可改，返回 false。
    pub fn set_filter(&mut self, f: PlateFilter) -> bool {
        if self.material == Material::Steel {
            return false;
        }
        self.filter = f;
        true
    }

    /// 板上有任一被认的踩板者时输出信号。
    pub fn powered(&self, on_plate: &[Occupant]) -> bool {
        on_plate.iter().any(|&o| self.filter.accepts(o))
    }
}

/// 普通门、活板门、栅栏门共用的开合规则：木的徒手可开，钢的需信号或钥匙。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Door {
    /// 材质。
    pub material: Material,
    /// 是否开着。
    pub open: bool,
}

/// 推拉门：离散开关，门内有实体则不关并提示受阻。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct SlidingDoor {
    /// 是否开着。
    pub open: bool,
}

/// 推拉门关闭被实体挡住。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Blocked;

/// 布帘可染的 8 色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dye {
    /// 白。
    White,
    /// 红。
    Red,
    /// 橙。
    Orange,
    /// 黄。
    Yellow,
    /// 绿。
    Green,
    /// 蓝。
    Blue,
    /// 紫。
    Purple,
    /// 黑。
    Black,
}

impl Dye {
    /// 全部 8 色。
    pub const ALL: [Dye; 8] = [
        Dye::White,
        Dye::Red,
        Dye::Orange,
        Dye::Yellow,
        Dye::Green,
        Dye::Blue,
        Dye::Purple,
        Dye::Black,
    ];
}

/// 布帘：右键开合，只影响视线，不影响碰撞等物理。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Curtain {
    /// 颜色。
    pub dye: Dye,
    /// 是否拉开。
    pub open: bool,
}

/// 定时器最短周期（秒）。
pub const CLOCK_MIN_S: u32 = 1;
/// 定时器最长周期（秒）。
pub const CLOCK_MAX_S: u32 = 600;

/// 定时器输出方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockMode {
    /// 每个周期末发一次脉冲。
    Pulse,
    /// 持续信号：每个周期末翻转一次，奇数个周期后为高。
    Level,
}

/// 定时器：每隔设定秒数输出一次脉冲或持续信号。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    period_ms: u64,
    /// 输出方式。
    pub mode: ClockMode,
}
