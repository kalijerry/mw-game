//! 车站、装卸设备、宿主交接货物的接口和停工原因。

use crate::stock::{Cargo, Wagon};
use crate::Pos;

/// 线路号上限；0 表示没设。
pub const MAX_LINE: u16 = 999;
/// 运行图的发车间隔上限，秒；0 表示装满或等够了就走。
pub const MAX_SLOT: u16 = 3600;
/// 缺货量上限，件。
pub const MAX_NEED: u16 = 4096;

/// 装卸设备。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Equipment {
    /// 矿石漏斗：只装散货。
    Chute,
    /// 翻车机：只卸散货。
    Tippler,
    /// 鹤管：装卸罐车。
    Arm,
    /// 冷藏月台：装卸冷藏车。
    ColdDock,
    /// 集装箱吊：装卸集装箱。
    BoxCrane,
    /// 长大件龙门吊。
    Gantry,
}

impl Equipment {
    /// 全部种类，登记和存档按这个顺序编号。
    pub const ALL: [Self; 6] = [
        Self::Chute,
        Self::Tippler,
        Self::Arm,
        Self::ColdDock,
        Self::BoxCrane,
        Self::Gantry,
    ];

    /// 能不能给这种车装（`load`）或卸。
    pub fn serves(self, wagon: Wagon, load: bool) -> bool {
        match self {
            Self::Chute => wagon == Wagon::Bulk && load,
            Self::Tippler => wagon == Wagon::Bulk && !load,
            Self::Arm => wagon == Wagon::Tank,
            Self::ColdDock => wagon == Wagon::Cold,
            Self::BoxCrane => wagon == Wagon::Container,
            Self::Gantry => wagon == Wagon::Long,
        }
    }

    /// 一台每秒搬多少：件数，鹤管是毫升。
    pub(crate) fn rate(self) -> u64 {
        match self {
            Self::Chute | Self::Tippler => 64,
            Self::Arm => 2000,
            Self::ColdDock | Self::Gantry => 16,
            Self::BoxCrane => 32,
        }
    }
}

/// 宿主的物品和流体编号。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// 三种机车的物品编号，顺序同 [`crate::Loco::ALL`]。
    pub locos: [u32; 3],
    /// 五种货车的物品编号，顺序同 [`Wagon::ALL`]。
    pub wagons: [u32; 5],
    /// 蒸汽机车烧的煤（物品）。
    pub coal: u32,
    /// 灰渣（物品）。
    pub ash: u32,
    /// 蒸汽机车喝的水（流体）。
    pub water: u32,
    /// 内燃机车烧的柴油（流体）。
    pub diesel: u32,
}

/// 车站的货物进出口。
pub trait StationIo {
    /// 车站进货一侧现有的货。
    fn stock(&mut self, station: Pos) -> Vec<(Cargo, u64)>;
    /// 从进货一侧取走至多 `n`，返回取到的量。
    fn take(&mut self, station: Pos, cargo: Cargo, n: u64) -> u64;
    /// 出货一侧现有多少 `cargo`，设了缺货量的车站靠它判断还要不要货。
    fn arrived(&mut self, station: Pos, cargo: Cargo) -> u64;
    /// 往出货一侧放至多 `n`，返回放下的量。
    fn put(&mut self, station: Pos, cargo: Cargo, n: u64) -> u64;
    /// 这件物品该装哪种车；流体一律装罐车，不会问到。
    fn class(&self, item: u32) -> Wagon;
}

/// 这条线为什么没在跑。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 没设线路号。
    NoLine,
    /// 车站边上没有铁轨。
    NoTrack,
    /// 没有同号的另一座车站。
    NoPartner,
    /// 同号的车站超过了上限。
    LineTaken,
    /// 两头都没有列车：把机车和货车放进进货格。
    NoTrain,
    /// 铁轨接不通。
    NoPath,
    /// 坡太陡、弯太多，连空车都拉不动。
    TooHeavy,
    /// 缺煤、水或柴油。
    NoFuel,
    /// 电力机车要全程接触网。
    NoWire,
    /// 通电的变电所不够。
    NoPower,
    /// 这头缺这种车的装车设备。
    NoLoader(Wagon),
    /// 对面缺这种车的卸车设备。
    NoUnloader(Wagon),
    /// 混编列车要编组场。
    NoYard,
    /// 前面的分区被别的车占着。
    Signal,
    /// 出货一侧满了，卸不下来。
    OutputFull,
}

/// 车站页面要显示的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StationView {
    /// 线路号。
    pub line: u16,
    /// 发车间隔，秒。
    pub slot: u16,
    /// 装满才发车。
    pub full: bool,
    /// 这条线优先。
    pub priority: bool,
    /// 收哪种车的货：0 全收，1 起是车种序号。
    pub takes: u8,
    /// 缺货量，0 是有货就送。
    pub need: u16,
    /// 这条线上有几座车站。
    pub stops: u8,
    /// 起点站连续正点的班数。
    pub streak: u64,
    /// 同线的另一座车站。
    pub partner: Option<Pos>,
    /// 机车和各节车；列车归这条线的起点站，两头都能看到。
    pub train: Option<(crate::Loco, Vec<(Wagon, u64)>)>,
    /// 列车是不是在路上。
    pub running: bool,
    /// 列车是不是停在本站。
    pub here: bool,
    /// 装卸设备台数，顺序同 [`Equipment::ALL`]。
    pub equipment: [u32; 6],
    /// 停工原因。
    pub stall: Option<Stall>,
}
