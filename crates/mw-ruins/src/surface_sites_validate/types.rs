//! 地表与海洋探索结构选址校验与区域审计报告类型定义。

use crate::surface_sites::SurfaceStructureKind;
use crate::surface_sites_themes::CampTheme;
use mw_world::Coord;
use mw_worldgen::climate::Biome;
use std::collections::BTreeMap;

/// 单个结构规格在静态不变量检查中发现的问题。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecIssue {
    /// 网格单元边长非正。
    NonPositiveCell(SurfaceStructureKind),
    /// 单元留白小于结构水平足迹半径。
    MarginSmallerThanReach(SurfaceStructureKind),
    /// 扣除双侧留白后的内部散列跨度非正。
    NonPositiveInnerSpan(SurfaceStructureKind),
    /// 出现万分比超出 `0..=10000`。
    PermilleOutOfRange(SurfaceStructureKind),
    /// 结构任一轴尺寸非正。
    NonPositiveSize(SurfaceStructureKind),
    /// 地下深度为负数。
    NegativeDepth(SurfaceStructureKind),
    /// 允许最大坡度为负数。
    NegativeMaxSlope(SurfaceStructureKind),
    /// 战利品表列表为空。
    EmptyLootTables(SurfaceStructureKind),
    /// 战利品表 ID 缺少合法 `surface:` 前缀。
    InvalidLootTablePrefix(SurfaceStructureKind),
    /// 存在重复的战利品表 ID。
    DuplicateLootTable(SurfaceStructureKind),
    /// 没有任何群系允许生成该结构。
    NoAllowedBiome(SurfaceStructureKind),
    /// 结构英文短名非法或无法往返解析。
    InvalidSlug(SurfaceStructureKind),
    /// 不同结构复用了相同的英文短名。
    DuplicateSlug(SurfaceStructureKind),
    /// 不同结构复用了相同的散列盐值基址。
    DuplicateSalt(SurfaceStructureKind),
}

/// 单个落点锚点在准入核验中的拒绝原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionRejection {
    /// 地面高度不符合该结构的海拔规则。
    ElevationDisallowed {
        /// 采样到的地面高度。
        ground: Coord,
        /// 当前海平面高度。
        sea_level: Coord,
    },
    /// 所在群系不允许生成该结构。
    BiomeDisallowed(Biome),
    /// 露营地主题与所在群系不匹配（或非露营地携带了主题）。
    CampThemeMismatch {
        /// 期望的露营地主题。
        expected: Option<CampTheme>,
        /// 锚点记录的实际主题。
        actual: Option<CampTheme>,
    },
    /// 旋转值不在 `0..4` 范围内。
    InvalidRotation(u8),
    /// 锚点尺寸与标准规格不一致。
    SizeMismatch,
    /// 锚点地下深度与标准规格不一致。
    DepthMismatch,
    /// 锚点战利品表引用与标准规格不一致。
    LootTablesMismatch,
    /// 锚点记录高度与高度来源实时采样不一致。
    TerrainHeightMismatch {
        /// 锚点记录的 Y 坐标。
        anchor_y: Coord,
        /// 高度来源实时采样得到的 Y 坐标。
        sampled_y: Coord,
    },
}

/// 两个结构锚点之间的 3D 包围盒重叠或水平间距不足记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpacingViolation {
    /// 首个锚点在输入切片中的下标。
    pub first_index: usize,
    /// 第二个锚点在输入切片中的下标。
    pub second_index: usize,
    /// 首个锚点的结构类型。
    pub first_kind: SurfaceStructureKind,
    /// 第二个锚点的结构类型。
    pub second_kind: SurfaceStructureKind,
    /// 两结构 3D 包围盒是否相交。
    pub bbox_overlaps: bool,
    /// 两结构包围盒在 XZ 平面上的切比雪夫间隙（重叠或贴边时为 0）。
    pub xz_gap: Coord,
}

/// 区域确定性选址审计汇总报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementAuditReport {
    /// 审计区域内命中的锚点总数。
    pub total_anchors: usize,
    /// 按结构类型统计的锚点数量。
    pub counts_by_kind: BTreeMap<SurfaceStructureKind, usize>,
    /// 未通过准入核验的锚点下标、类型及拒绝原因。
    pub rejected_anchors: Vec<(usize, SurfaceStructureKind, AdmissionRejection)>,
    /// 检测到的包围盒重叠或水平间距违规记录。
    pub spacing_violations: Vec<SpacingViolation>,
}

impl PlacementAuditReport {
    /// 若无准入拒绝且无间距违规，返回 `true`。
    pub fn is_clean(&self) -> bool {
        self.rejected_anchors.is_empty() && self.spacing_violations.is_empty()
    }
}
