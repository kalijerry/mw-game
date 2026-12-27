//! 一座塔现在的样子，以及它能带多少物理位、多容易出错。

/// 一对配好的芯片有多少物理位。
pub const PHYSICAL_PER_PAIR: u64 = 100;
/// 一个芯片座装几对。
pub const PAIRS_PER_MOUNT: u64 = 2;
/// 制冷满额时，最冷一级每秒带得走多少热。
pub const HEAT_CAP: u64 = 400;

/// 条件最好时每步的出错率，百万分比。
const BASE_ERROR: u64 = 3_000;
const MILLION: u64 = 1_000_000;

/// 两种机器。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Machine {
    /// 通用机：什么题都解，要纠错。
    #[default]
    General,
    /// 专用机：只解一类题，用配不上对的芯片。
    Special,
}

impl Machine {
    /// 要几级制冷；每级要一份氦三。
    pub const fn stages(self) -> u64 {
        match self {
            Self::General => 4,
            Self::Special => 2,
        }
    }
}

/// 宿主每秒给出的样子。没接上的都是 0。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rig {
    /// 哪种机器。
    pub machine: Machine,
    /// 控制柜正下方连着几级制冷。
    pub stages: u64,
    /// 制冷级下面连着几个芯片座。
    pub mounts: u64,
    /// 装了几对配好的芯片。
    pub pairs: u64,
    /// 装了几片配不上对的芯片，专用机用。
    pub odds: u64,
    /// 几束普通控制线。
    pub lines: u64,
    /// 几束复用控制线。
    pub muxed: u64,
    /// 几份氦三。
    pub helium: u64,
    /// 冷却水分到需求的千分之几。
    pub cold: u64,
    /// 旁边几台大电机一类的设备。
    pub noisy: u64,
    /// 贴着芯片座几块屏蔽板。
    pub shields: u64,
    /// 供足了电。
    pub powered: bool,
}

/// 开不了工的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    /// 制冷级不够。
    Stages,
    /// 没有芯片座。
    Mount,
    /// 氦三不够。
    Helium,
    /// 没有芯片。
    Chips,
    /// 没有控制线。
    Lines,
    /// 没有冷却水。
    Cooling,
    /// 热量超过制冷能力两倍。
    Warm,
    /// 物理位不够拼出一个逻辑位。
    TooFew,
    /// 题目太长，这个出错率算不完。
    TooLong,
    /// 专用机不解这类题。
    Unsuited,
    /// 没有题带。
    Tape,
    /// 没供足电。
    Power,
}

/// 通用机算出来的运行状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    /// 用得上的物理位。
    pub physical: u64,
    /// 带进最冷一级的热。
    pub heat: u64,
    /// 此刻带得走多少热。
    pub cap: u64,
    /// 每步出错率，百万分比。
    pub error: u64,
}

impl Rig {
    /// 屏蔽板挡不掉的噪声：一台大电机要两块板。
    pub fn noise(&self) -> u64 {
        (self.noisy * 2).saturating_sub(self.shields)
    }

    /// 塔搭齐了没有；两种机器都要。
    pub(crate) fn built(&self) -> Result<(), Block> {
        let need = self.machine.stages();
        if self.stages < need {
            Err(Block::Stages)
        } else if self.mounts == 0 {
            Err(Block::Mount)
        } else if self.helium < need {
            Err(Block::Helium)
        } else if self.cold == 0 {
            Err(Block::Cooling)
        } else {
            Ok(())
        }
    }

    /// 通用机现在的状态。
    pub fn state(&self) -> Result<State, Block> {
        self.built()?;
        let pairs = self.pairs.min(self.mounts * PAIRS_PER_MOUNT);
        if pairs == 0 {
            return Err(Block::Chips);
        }
        let driven = self.lines * 50 + self.muxed * 100;
        if driven == 0 {
            return Err(Block::Lines);
        }
        let heat = pairs * 10 + self.lines * 30 + self.muxed * 35;
        let cap = (HEAT_CAP * self.cold.min(1_000) / 1_000).max(1);
        if heat > cap * 2 {
            return Err(Block::Warm);
        }
        // 没超额时按满额算，超了按平方涨。
        let load = (heat * 1_000).div_ceil(cap).max(1_000);
        let error = BASE_ERROR * load * load / MILLION * (4 + self.noise()) / 4;
        Ok(State {
            physical: driven.min(pairs * PHYSICAL_PER_PAIR),
            heat,
            cap,
            error,
        })
    }
}
