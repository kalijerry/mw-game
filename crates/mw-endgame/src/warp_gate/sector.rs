//! 跃迁门环上的十二个扇区件：三种段型交错排，每件分三档。
//!
//! 环位 `0..12`，段型是环位除以三的余数（承力、供能、控制），方位是环位除以三的商。
//! 相邻两个环位的档位最多差一档：甲和乙挨不到一起，中间要垫混档。

use super::Side;

/// 环上的扇区数。
pub const SECTOR_COUNT: u8 = 12;

/// 段型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectorKind {
    /// 承力段：同方位的另外两段要架在它上面。
    Bearing,
    /// 供能段：单独试就是带载测试，最费电。
    Power,
    /// 控制段。
    Control,
}

impl SectorKind {
    /// 固定顺序，同环位除以三的余数。
    pub const ALL: [SectorKind; 3] = [SectorKind::Bearing, SectorKind::Power, SectorKind::Control];

    /// 这个环位要装哪种段。
    pub fn at(pos: u8) -> Self {
        Self::ALL[usize::from(pos % 3)]
    }

    /// 走样退下来的件的物品键。
    pub fn rework_key(self) -> &'static str {
        match self {
            SectorKind::Bearing => "warp_sector_bearing_rework",
            SectorKind::Power => "warp_sector_power_rework",
            SectorKind::Control => "warp_sector_control_rework",
        }
    }
}

/// 扇区件的档位。顺序即高低，相邻扇区最多差一档。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Grade {
    /// 乙档：全用降档件。
    Low,
    /// 混档：承接甲乙之间。
    Mid,
    /// 甲档：全用正品件。
    High,
}

impl Grade {
    /// 固定顺序：乙档、混档、甲档。
    pub const ALL: [Grade; 3] = [Grade::Low, Grade::Mid, Grade::High];

    /// 页面环图上的字母。
    pub fn letter(self) -> char {
        match self {
            Grade::Low => 'B',
            Grade::Mid => 'M',
            Grade::High => 'A',
        }
    }

    /// 两个相邻扇区的档位能不能挨着。
    pub fn fits(self, other: Grade) -> bool {
        (self as u8).abs_diff(other as u8) <= 1
    }
}

/// 一件扇区件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sector {
    /// 段型。
    pub kind: SectorKind,
    /// 档位。
    pub grade: Grade,
    /// 厂里整段预装、出厂前试过的件：吊上去就算过，不用冷源车单独试。只有甲档。
    pub prebuilt: bool,
}

impl Sector {
    /// 现场装配机拼的件。
    pub const fn loose(kind: SectorKind, grade: Grade) -> Self {
        Self {
            kind,
            grade,
            prebuilt: false,
        }
    }

    /// 厂里预装、整件发运来的件。
    pub const fn prebuilt(kind: SectorKind) -> Self {
        Self {
            kind,
            grade: Grade::High,
            prebuilt: true,
        }
    }

    /// 全部扇区件：九种现场件，加三种预装件。
    pub fn all() -> impl Iterator<Item = Sector> {
        let loose = SectorKind::ALL.into_iter().flat_map(|kind| {
            let grades = Grade::ALL.into_iter().rev();
            grades.map(move |grade| Sector::loose(kind, grade))
        });
        loose.chain(SectorKind::ALL.into_iter().map(Sector::prebuilt))
    }

    /// 物品稳定键（不含 `base:` 前缀）。
    pub fn item_key(self) -> &'static str {
        use Grade::{High, Low, Mid};
        use SectorKind::{Bearing, Control, Power};
        if self.prebuilt {
            return match self.kind {
                Bearing => "warp_sector_bearing_pre",
                Power => "warp_sector_power_pre",
                Control => "warp_sector_control_pre",
            };
        }
        match (self.kind, self.grade) {
            (Bearing, High) => "warp_sector_bearing_a",
            (Bearing, Mid) => "warp_sector_bearing_m",
            (Bearing, Low) => "warp_sector_bearing_b",
            (Power, High) => "warp_sector_power_a",
            (Power, Mid) => "warp_sector_power_m",
            (Power, Low) => "warp_sector_power_b",
            (Control, High) => "warp_sector_control_a",
            (Control, Mid) => "warp_sector_control_m",
            (Control, Low) => "warp_sector_control_b",
        }
    }

    /// 按物品键反查，带不带 `base:` 都行。
    pub fn from_item_key(key: &str) -> Option<Self> {
        let bare = key.strip_prefix("base:").unwrap_or(key);
        Self::all().find(|s| s.item_key() == bare)
    }
}

/// 环位归哪个方位。
pub fn side_of(pos: u8) -> Side {
    Side::ALL[usize::from(pos / 3) % 4]
}
