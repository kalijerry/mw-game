//! 热线上的四种设备和它们各自的状态。

use crate::table::{Batch, Nuclide, UNIT};

/// 分离一批要几秒。
pub const SPLIT_SECS: u32 = 4;
/// 稳定化一批要几秒。
pub const FIX_SECS: u32 = 10;
/// 通着电的锁存柜每过这么多秒才走一次衰变。
pub const LATCH_SLOW: u64 = 20;
/// 锁存柜最多存多少毫份。
pub const LATCH_CAP: u64 = 4_000 * UNIT;
/// 锁存柜攒到多少毫份才放行，免得一点料就占一次中子源。
pub const LATCH_RELEASE: u64 = 400 * UNIT;

/// 设备种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// 超重靶站：束流打靶，出新生重核。
    Target,
    /// 快速分离室：从一批里挑出一种核素，剩下的留在盘里继续衰变。
    Splitter,
    /// 冷冻锁存柜：拖慢衰变，攒料。
    Latch,
    /// 稳定化炉：用中子源把核素推上稳定岛。
    Fixer,
}

/// 靶有多厚。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Thickness {
    /// 薄靶，不用冷却块。
    Thin,
    /// 中厚靶。
    Medium,
    /// 厚靶。
    Thick,
}

impl Thickness {
    /// 全部，从薄到厚。
    pub const ALL: [Self; 3] = [Self::Thin, Self::Medium, Self::Thick];

    /// 每秒打出多少份新生重核。
    pub const fn yield_per_sec(self) -> u64 {
        match self {
            Self::Thin => 40,
            Self::Medium => 100,
            Self::Thick => 220,
        }
    }

    /// 周围一圈（含斜角）要有几块靶冷却块；不够时产率减半。
    pub const fn coolers(self) -> u8 {
        match self {
            Self::Thin => 0,
            Self::Medium => 4,
            Self::Thick => 10,
        }
    }
}

/// 一次打多久。打得久总量多，但先出的已经衰变了。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Run {
    /// 8 秒：几乎都是新生重核。
    #[default]
    Short,
    /// 24 秒：过渡重核最多。
    Middle,
    /// 72 秒：近岛重核和副产最多。
    Long,
}

impl Run {
    /// 全部，从短到长。
    pub const ALL: [Self; 3] = [Self::Short, Self::Middle, Self::Long];

    /// 打几秒。
    pub const fn secs(self) -> u32 {
        match self {
            Self::Short => 8,
            Self::Middle => 24,
            Self::Long => 72,
        }
    }
}

/// 一台设备的全部状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// 种类。
    pub kind: Kind,
    /// 靶站下一次打多久。
    pub run: Run,
    /// 分离室挑哪种核素。
    pub pick: Nuclide,
    /// 在做的这一批还差几秒；没有在做为 0。
    pub left: u32,
    /// 在打的靶。
    pub target: Option<Thickness>,
    /// 正在做的料；锁存柜里存着的也在这。
    pub batch: Batch,
    /// 做好、等着送走的料。
    pub ready: Batch,
    /// 挑剩的料，继续衰变，变完了出货。
    pub tray: Batch,
    /// 攒着的稳定岛核素，毫份。
    pub island: u64,
    /// 已订给它、还在路上的批次。
    pub inbound: bool,
    /// 做完了几批。
    pub made: u64,
}

impl Cell {
    /// 一台空设备。
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            run: Run::default(),
            pick: Nuclide::Fresh,
            left: 0,
            target: None,
            batch: Batch::default(),
            ready: Batch::default(),
            tray: Batch::default(),
            island: 0,
            inbound: false,
            made: 0,
        }
    }

    /// 有事在做，要给电。
    pub fn working(&self) -> bool {
        self.left > 0 || (self.kind == Kind::Latch && self.batch.hot() > 0)
    }

    /// 完全静止：推进多久都不会变。
    pub fn is_still(&self) -> bool {
        self.left == 0
            && !self.inbound
            && self.batch.is_empty()
            && self.ready.is_empty()
            && self.tray.hot() == 0
    }

    /// 能不能再接一批。
    pub(crate) fn open(&self) -> bool {
        match self.kind {
            Kind::Target => false,
            Kind::Latch => !self.inbound && self.batch.hot() < LATCH_CAP,
            Kind::Splitter | Kind::Fixer => {
                !self.inbound && self.batch.is_empty() && self.ready.is_empty()
            }
        }
    }

    /// 衰变一秒；锁存柜通着电时每 [`LATCH_SLOW`] 秒才走一次。
    pub(crate) fn decay(&mut self, now_s: u64, powered: bool) {
        let held = self.kind == Kind::Latch && powered && now_s % LATCH_SLOW != 0;
        if !held {
            self.batch.decay();
        }
        self.ready.decay();
        self.tray.decay();
    }
}
