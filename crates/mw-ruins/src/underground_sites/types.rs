//! 地下与考古遗迹的结构类型、布局规格与锚点数据结构定义。

use mw_world::{BlockPos, Coord};

/// 四类地下/考古遗迹结构谱系（废弃矿井、地牢、铜石试炼密室、古道遗址）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum UndergroundSiteKind {
    /// 废弃矿井。
    Mineshaft,
    /// 地下地牢。
    Dungeon,
    /// 铜石试炼密室。
    TrialChamber,
    /// 古道遗址。
    AncientRoadRuins,
}

impl UndergroundSiteKind {
    /// 全部 4 类地下/考古遗迹的固定顺序列表。
    pub const ALL: [Self; 4] = [
        Self::Mineshaft,
        Self::Dungeon,
        Self::TrialChamber,
        Self::AncientRoadRuins,
    ];

    /// 返回遗迹类型的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Mineshaft => "mineshaft",
            Self::Dungeon => "dungeon",
            Self::TrialChamber => "trial_chamber",
            Self::AncientRoadRuins => "ancient_road_ruins",
        }
    }

    /// 按英文短名解析遗迹类型（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    /// 返回该遗迹类型在单元散列中使用的基础盐值。
    pub const fn salt(self) -> u32 {
        0x5547_0000 + ((self as u32) << 4)
    }
}

/// 单类地下遗迹的确定性网格布局规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndergroundSiteSpec {
    /// 遗迹类型。
    pub kind: UndergroundSiteKind,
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

impl UndergroundSiteSpec {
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
        let reach = self.reach();
        if reach <= 0 || self.margin < reach {
            return Err("margin must be >= reach");
        }
        match self.margin.checked_mul(2) {
            Some(two_margin) if self.cell > two_margin => Ok(()),
            _ => Err("cell must exceed twice margin"),
        }
    }
}

/// 一个确定性落点的地下遗迹锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndergroundSiteAnchor {
    /// 遗迹类型。
    pub kind: UndergroundSiteKind,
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
