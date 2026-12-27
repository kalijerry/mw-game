//! 冷量档位和管子：漏冷与流量上限。

/// 冷量档位。不同档不能走同一张管网，也不能互相顶替。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    /// 循环冷却水：接近常温，管子不漏冷。
    CoolingWater,
    /// 冷水。
    Chilled,
    /// 冷冻盐水。
    Brine,
    /// 液氮温区。
    Nitrogen,
    /// 液氦温区。
    Helium,
}

/// 管径。粗管流量是细管的 4 倍，漏冷是 2 倍。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Bore {
    /// 细管。
    Small,
    /// 粗管。
    Large,
}

/// 管子外面包什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wrap {
    /// 裸管。
    Bare,
    /// 保温层：漏冷约为裸管的五分之一。
    Insulated,
    /// 真空夹套：低温管用，漏冷最少。
    Vacuum,
}

/// 一格管子。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pipe {
    /// 管径。
    pub bore: Bore,
    /// 外包层。
    pub wrap: Wrap,
}

impl Pipe {
    /// 这格每秒最多过多少冷量。
    pub const fn flow(self) -> u64 {
        match self.bore {
            Bore::Small => 1_000,
            Bore::Large => 4_000,
        }
    }

    /// 这格走 `grade` 档时每秒漏掉多少冷量。
    pub const fn leak(self, grade: Grade) -> u64 {
        let small = grade.leak_per_cell(self.wrap);
        match self.bore {
            Bore::Small => small,
            Bore::Large => small * 2,
        }
    }
}

impl Grade {
    /// 一格细管每秒漏掉多少冷量。
    pub const fn leak_per_cell(self, wrap: Wrap) -> u64 {
        let [bare, insulated, vacuum] = match self {
            Self::CoolingWater => [0, 0, 0],
            Self::Chilled => [5, 1, 1],
            Self::Brine => [10, 2, 1],
            Self::Nitrogen => [40, 8, 2],
            Self::Helium => [200, 40, 6],
        };
        match wrap {
            Wrap::Bare => bare,
            Wrap::Insulated => insulated,
            Wrap::Vacuum => vacuum,
        }
    }

    /// 一段长 `cells` 格、自己要保冷的线路（如超导电缆）每秒要多少冷量。
    pub const fn line_demand(self, wrap: Wrap, cells: u64) -> u64 {
        self.leak_per_cell(wrap).saturating_mul(cells)
    }
}
