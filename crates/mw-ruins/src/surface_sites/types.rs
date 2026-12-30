//! 地表与海洋探索结构的类型枚举、海拔准入规则与规格结构体定义。

/// 探索结构谱系（共 12 类，覆盖地表遗迹、海洋遗迹与多群系营地）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SurfaceStructureKind {
    /// 沙丘金字塔。
    DesertPyramid,
    /// 沙丘古井。
    DesertWell,
    /// 雨林神庙。
    JungleTemple,
    /// 湿地小屋。
    SwampHut,
    /// 冰原雪屋。
    Igloo,
    /// 沉船残骸。
    Shipwreck,
    /// 海底遗迹。
    OceanRuins,
    /// 深海神殿。
    OceanMonument,
    /// 林地大宅。
    WoodlandMansion,
    /// 劫掠哨塔。
    RaiderOutpost,
    /// 残破传送门。
    RuinedPortal,
    /// 废弃露营地。
    AbandonedCamp,
}

impl SurfaceStructureKind {
    /// 全部 12 类地表与海洋探索结构的固定顺序列表。
    pub const ALL: [Self; 12] = [
        Self::DesertPyramid,
        Self::DesertWell,
        Self::JungleTemple,
        Self::SwampHut,
        Self::Igloo,
        Self::Shipwreck,
        Self::OceanRuins,
        Self::OceanMonument,
        Self::WoodlandMansion,
        Self::RaiderOutpost,
        Self::RuinedPortal,
        Self::AbandonedCamp,
    ];

    /// 供 `/locate`、存档索引与制图检索使用的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        match self {
            Self::DesertPyramid => "desert_pyramid",
            Self::DesertWell => "desert_well",
            Self::JungleTemple => "jungle_temple",
            Self::SwampHut => "swamp_hut",
            Self::Igloo => "igloo",
            Self::Shipwreck => "shipwreck",
            Self::OceanRuins => "ocean_ruins",
            Self::OceanMonument => "ocean_monument",
            Self::WoodlandMansion => "woodland_mansion",
            Self::RaiderOutpost => "raider_outpost",
            Self::RuinedPortal => "ruined_portal",
            Self::AbandonedCamp => "abandoned_camp",
        }
    }

    /// 按英文短名解析结构类型（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.slug() == key)
    }

    /// 每类结构在单元散列中使用的独立盐值基址。
    pub const fn salt(self) -> u32 {
        0x5354_0000 + ((self as u32) << 4)
    }
}

/// 相对于 [`mw_worldgen::terrain::SEA_LEVEL`] 的地表高度选址规则。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevationRule {
    /// 严格高于海平面（陆地建筑）。
    AboveSea,
    /// 陆地或浅滩（允许贴近水线）。
    ShallowOrLand {
        /// 允许低于海平面的最大深度（格）。
        max_depth: i64,
    },
    /// 浅海或深海海底。
    Submerged {
        /// 要求低于海平面的最小深度（格）。
        min_depth: i64,
    },
    /// 深海海床。
    DeepOcean {
        /// 要求低于海平面的最小深度（格）。
        min_depth: i64,
    },
}

impl ElevationRule {
    /// 判断给定地表高度 `ground` 相对 `sea_level` 是否满足该选址规则。
    pub const fn allows(self, ground: i64, sea_level: i64) -> bool {
        match self {
            Self::AboveSea => ground > sea_level,
            Self::ShallowOrLand { max_depth } => ground >= sea_level.saturating_sub(max_depth),
            Self::Submerged { min_depth } => ground <= sea_level.saturating_sub(min_depth),
            Self::DeepOcean { min_depth } => ground <= sea_level.saturating_sub(min_depth),
        }
    }
}

/// 单类结构的确定性生成规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSiteSpec {
    /// 结构类型。
    pub kind: SurfaceStructureKind,
    /// 网格单元边长（世界格，64 位）。
    pub cell: i64,
    /// 单元内边距，必须不小于足迹半径 [`Self::reach`]，以保证单单元内完整落盘。
    pub margin: i64,
    /// 出现万分比（与 [`crate::Rolls`] 的 `0..=9999` 判定范围一致）。
    pub present_permille: u16,
    /// 原始朝向尺寸 `[width_x, height_y, depth_z]`。
    pub size: [i64; 3],
    /// 地表基准面以下的地下室/地基深度。
    pub depth_below_ground: i64,
    /// 采样点允许的最大高差。
    pub max_slope: i64,
    /// 相对海平面的高度准入规则。
    pub elevation: ElevationRule,
    /// 该结构可能包含的战利品表引用 ID（不含玩法包依赖）。
    pub loot_tables: &'static [&'static str],
}

impl SurfaceSiteSpec {
    /// 旋转后水平方向上相对于锚点中心的最大延伸半径。
    pub const fn reach(self) -> i64 {
        let hx = self.size[0] / 2 + 1;
        let hz = self.size[2] / 2 + 1;
        if hx >= hz {
            hx
        } else {
            hz
        }
    }
}
