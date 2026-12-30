//! 炽隙维度大型遗迹的类型定义、堡垒构型、布局规格与锚点数据结构。

use mw_world::{BlockPos, Coord};

/// 炽隙维度两类大型遗迹。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CinderSiteKind {
    /// 炽隙要塞。
    Citadel,
    /// 堡垒遗迹。
    Bastion,
}

impl CinderSiteKind {
    /// 全部 2 类炽隙遗迹的固定顺序列表。
    pub const ALL: [Self; 2] = [Self::Citadel, Self::Bastion];

    /// 返回遗迹类型的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        ["cinder_citadel", "bastion_ruin"][self as usize]
    }

    /// 按英文短名解析遗迹类型（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    /// 返回该遗迹类型在单元散列中使用的基础盐值。
    pub const fn salt(self) -> u32 {
        0x4349_0000 + ((self as u32) << 4)
    }
}

/// 堡垒遗迹的 4 类结构构型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BastionLayout {
    /// 桥梁构型。
    Bridge,
    /// 厩舍构型。
    Stables,
    /// 居所构型。
    Housing,
    /// 金库构型。
    Treasury,
}

pub(super) const CITADEL_LOOT: &[&str] =
    &["cinder:citadel_brew_chest", "cinder:citadel_gold_chest"];
pub(super) const BASTION_LOOT: &[&str] = &[
    "cinder:bastion_bridge",
    "cinder:bastion_stables",
    "cinder:bastion_housing",
    "cinder:bastion_treasury",
];

impl BastionLayout {
    /// 全部 4 类堡垒构型的固定顺序列表。
    pub const ALL: [Self; 4] = [Self::Bridge, Self::Stables, Self::Housing, Self::Treasury];

    /// 返回堡垒构型的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        ["bridge", "stables", "housing", "treasury"][self as usize]
    }

    /// 按英文短名解析堡垒构型（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|l| l.slug() == key)
    }

    /// 返回该堡垒构型关联的战利品表 ID。
    pub const fn loot_table_id(self) -> &'static str {
        BASTION_LOOT[self as usize]
    }
}

/// 单类炽隙遗迹的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderSiteSpec {
    /// 遗迹类型。
    pub kind: CinderSiteKind,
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

impl CinderSiteSpec {
    /// 水平方向上相对于锚点中心的最大延伸半径（兼容 90° 旋转）。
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

/// 一个确定性落点的炽隙遗迹锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderSiteAnchor {
    /// 遗迹类型。
    pub kind: CinderSiteKind,
    /// 堡垒构型；炽隙要塞为 `None`。
    pub bastion_layout: Option<BastionLayout>,
    /// 锚点底面中心世界坐标。
    pub pos: BlockPos,
    /// 未旋转尺寸 `[width_x, height_y, depth_z]`。
    pub size: [Coord; 3],
    /// 顺时针 90° 旋转次数（`0..4`）。
    pub rotation: u8,
    /// 供箱体与机关使用的稳定 64 位种子键。
    pub site_key: u64,
    /// 关联战利品表 ID 列表。
    pub loot_tables: &'static [&'static str],
}
