//! A fixed five-by-five board. Each adjacent cell shares an edge.
mod layout;
mod preview;
mod save;
mod state;
mod steam;
pub use layout::*;
pub use preview::*;
pub use state::*;
pub use steam::SteamDraw;

/// 棋盘行数。
pub const ROWS: usize = 5;
/// 棋盘列数。
pub const COLS: usize = 5;
/// 无加固板时的堆壳热容量（毫热）。
pub const SHELL_CAPACITY_MHEAT: i64 = 9_600_000;
/// 燃料棒或碳化硼控制棒的初始寿命（按满功率每毫秒扣 2、降功率每毫秒扣 1 计）。
pub const ROD_LIFE_HALF_MS: u64 = 14_400_000;

/// 每块加固板给堆壳增加的容量（毫热）。
pub const PLATING_MHEAT: i64 = 500_000;
/// 一块冷却剂缓存块一次最多吸走的热量（毫热）。
pub const COOLANT_MHEAT: i64 = 600_000;

/// 带 `plates` 块加固板时的堆壳容量（毫热）。
pub fn capacity_mheat(plates: usize) -> i64 {
    SHELL_CAPACITY_MHEAT + PLATING_MHEAT * plates as i64
}

/// 降功率、恢复、停堆、重启四条温度线，按堆壳容量的 50%、40%、80%、20% 取（单位同 `shell_x24`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Lines {
    /// 满功率进入降功率的高温线（50%）。
    pub high: i64,
    /// 降功率恢复满功率的降温线（40%）。
    pub low: i64,
    /// 降功率触发停堆的危险线（80%）。
    pub stop: i64,
    /// 停堆后自动重启的降温线（20%）。
    pub start: i64,
}

impl Lines {
    /// 按加固份数 `plates` 计算四条温度阈值线。
    pub fn for_plates(plates: usize) -> Self {
        let cap = capacity_mheat(plates) * 24;
        Self {
            high: cap / 2,
            low: cap * 2 / 5,
            stop: cap * 4 / 5,
            start: cap / 5,
        }
    }
}

/// 堆芯运行模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 满功率运行（倍率 2）。
    Full,
    /// 降功率运行（倍率 1）。
    Derated,
    /// 停堆（倍率 0）。
    Stopped,
}

impl Mode {
    fn factor(self) -> u64 {
        match self {
            Self::Full => 2,
            Self::Derated => 1,
            Self::Stopped => 0,
        }
    }
}

impl Core {
    /// 是否处于手动停堆状态。
    pub fn manual_stop(&self) -> bool {
        self.manual_stop
    }
}
