//! 终境浮空外岛结构类型、布局规格与锚点数据结构定义。

use mw_world::{BlockPos, Coord};

/// 终境浮空外岛三类结构锚点类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VoidSiteKind {
    /// 折跃果林。
    WarpGrove,
    /// 终境城高塔。
    VoidCity,
    /// 浮空帆舰。
    SkyShip,
}

pub(super) const WARP_GROVE_LOOT: &[&str] = &["void:warp_grove_cache"];
pub(super) const VOID_CITY_LOOT: &[&str] = &["void:void_city_tower", "void:sky_ship_chest"];
pub(super) const SKY_SHIP_LOOT: &[&str] = &["void:sky_ship_chest"];

impl VoidSiteKind {
    /// 全部 3 类终境浮空结构的固定顺序列表。
    pub const ALL: [Self; 3] = [Self::WarpGrove, Self::VoidCity, Self::SkyShip];

    /// 返回结构类型的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        ["warp_grove", "void_city", "sky_ship"][self as usize]
    }

    /// 按英文短名解析结构类型（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    /// 返回该结构类型在单元散列中使用的基础盐值。
    pub const fn salt(self) -> u32 {
        0x564F_0000 + ((self as u32) << 4)
    }
}

/// 单类终境浮空结构的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoidSiteSpec {
    /// 结构类型。
    pub kind: VoidSiteKind,
    /// 网格单元边长（世界格）。
    pub cell: Coord,
    /// 单元边缘留白（须不小于 [`Self::reach`]）。
    pub margin: Coord,
    /// 出现万分比阈值（`0..=10000`）。
    pub present_permille: u16,
    /// 未旋转尺寸 `[width_x, height_y, depth_z]`。
    pub size: [Coord; 3],
    /// 锚点底面允许的最低 Y 坐标。
    pub min_y: Coord,
    /// 锚点底面允许的最高 Y 坐标。
    pub max_y: Coord,
    /// 关联战利品表 ID 列表。
    pub loot_tables: &'static [&'static str],
}

impl VoidSiteSpec {
    /// 水平方向相对于锚点中心的最大延伸半径（兼容 90° 旋转）。
    pub const fn reach(self) -> Coord {
        let (hx, hz) = (self.size[0] / 2 + 1, self.size[2] / 2 + 1);
        if hx >= hz {
            hx
        } else {
            hz
        }
    }

    /// 校验布局参数自洽性，确保 `margin >= reach` 且单元内部存在有效散列空间。
    pub const fn validate_layout(self) -> Result<(), &'static str> {
        if self.cell <= 0 || self.size[0] <= 0 || self.size[1] <= 0 || self.size[2] <= 0 {
            return Err("cell and dimensions must be positive");
        }
        if self.min_y > self.max_y {
            return Err("min_y must not exceed max_y");
        }
        if self.reach() <= 0 || self.margin < self.reach() {
            return Err("margin must be >= reach");
        }
        match self.margin.checked_mul(2) {
            Some(two_margin) if self.cell > two_margin => Ok(()),
            _ => Err("cell must exceed twice margin"),
        }
    }
}

/// 一个确定性落点的终境浮空外岛结构锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoidSiteAnchor {
    /// 结构类型。
    pub kind: VoidSiteKind,
    /// 锚点底面中心世界坐标。
    pub pos: BlockPos,
    /// 未旋转尺寸 `[width_x, height_y, depth_z]`。
    pub size: [Coord; 3],
    /// 顺时针 90° 旋转次数（`0..4`）。
    pub rotation: u8,
    /// 供箱体与机关使用的稳定 64 位种子键。
    pub site_key: u64,
    /// 终境城高塔层数（1..=4）；其余类型为 0。
    pub tower_floors: u8,
    /// 终境城是否伴生悬空帆舰；`SkyShip` 恒为 true，`WarpGrove` 恒为 false。
    pub has_sky_ship: bool,
    /// 关联战利品表 ID 列表。
    pub loot_tables: &'static [&'static str],
}
