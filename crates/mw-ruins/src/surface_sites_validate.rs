//! 地表与海洋探索结构的规格不变量校验、群系/高度准入判定、最小间距检查与区域审计。
//!
//! 本模块为纯底座只读校验器，仅依赖 64 位 [`Coord`]、`i128` 防溢出距离计算与现有选址查询，
//! 不引入任何新依赖或外部状态。

use crate::surface_sites::{surface_site_spec, SurfaceSiteSpec, SurfaceStructureKind};
use crate::surface_sites_query::{surface_anchors_in, surface_site_bbox, SurfaceSiteAnchor};
use crate::surface_sites_themes::{biome_allowed_for_structure, CampTheme};
use mw_world::Coord;
use mw_worldgen::climate::{Biome, ClimateSource};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};
use std::collections::{BTreeMap, BTreeSet};

/// 单个结构规格在静态不变量检查中发现的问题。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpecIssue {
    NonPositiveCell(SurfaceStructureKind),
    MarginSmallerThanReach(SurfaceStructureKind),
    NonPositiveInnerSpan(SurfaceStructureKind),
    PermilleOutOfRange(SurfaceStructureKind),
    NonPositiveSize(SurfaceStructureKind),
    NegativeDepth(SurfaceStructureKind),
    NegativeMaxSlope(SurfaceStructureKind),
    EmptyLootTables(SurfaceStructureKind),
    InvalidLootTablePrefix(SurfaceStructureKind),
    DuplicateLootTable(SurfaceStructureKind),
    NoAllowedBiome(SurfaceStructureKind),
    InvalidSlug(SurfaceStructureKind),
    DuplicateSlug(SurfaceStructureKind),
    DuplicateSalt(SurfaceStructureKind),
}

/// 单个落点锚点在准入核验中的拒绝原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AdmissionRejection {
    ElevationDisallowed {
        ground: Coord,
        sea_level: Coord,
    },
    BiomeDisallowed(Biome),
    CampThemeMismatch {
        expected: Option<CampTheme>,
        actual: Option<CampTheme>,
    },
    InvalidRotation(u8),
    SizeMismatch,
    DepthMismatch,
    LootTablesMismatch,
    TerrainHeightMismatch {
        anchor_y: Coord,
        sampled_y: Coord,
    },
}

/// 两个结构锚点之间的 3D 包围盒重叠或水平间距不足记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpacingViolation {
    pub first_index: usize,
    pub second_index: usize,
    pub first_kind: SurfaceStructureKind,
    pub second_kind: SurfaceStructureKind,
    pub bbox_overlaps: bool,
    /// 两结构包围盒在 XZ 平面上的切比雪夫间隙（重叠或贴边时为 0）。
    pub xz_gap: Coord,
}

/// 区域确定性选址审计汇总报告。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacementAuditReport {
    pub total_anchors: usize,
    pub counts_by_kind: BTreeMap<SurfaceStructureKind, usize>,
    pub rejected_anchors: Vec<(usize, SurfaceStructureKind, AdmissionRejection)>,
    pub spacing_violations: Vec<SpacingViolation>,
}

impl PlacementAuditReport {
    pub fn is_clean(&self) -> bool {
        self.rejected_anchors.is_empty() && self.spacing_violations.is_empty()
    }
}

/// 校验单个 [`SurfaceSiteSpec`] 的全部静态几何与元数据不变量。
pub fn validate_surface_site_spec(spec: &SurfaceSiteSpec) -> Vec<SpecIssue> {
    let kind = spec.kind;
    let mut issues = Vec::new();
    if spec.cell <= 0 {
        issues.push(SpecIssue::NonPositiveCell(kind));
    }
    if spec.margin < spec.reach() {
        issues.push(SpecIssue::MarginSmallerThanReach(kind));
    }
    let inner = spec
        .margin
        .checked_mul(2)
        .and_then(|twice| spec.cell.checked_sub(twice));
    if inner.map_or(true, |w| w <= 0) {
        issues.push(SpecIssue::NonPositiveInnerSpan(kind));
    }
    if spec.present_permille > 10_000 {
        issues.push(SpecIssue::PermilleOutOfRange(kind));
    }
    if spec.size.iter().any(|&v| v <= 0) {
        issues.push(SpecIssue::NonPositiveSize(kind));
    }
    if spec.depth_below_ground < 0 {
        issues.push(SpecIssue::NegativeDepth(kind));
    }
    if spec.max_slope < 0 {
        issues.push(SpecIssue::NegativeMaxSlope(kind));
    }
    if spec.loot_tables.is_empty() {
        issues.push(SpecIssue::EmptyLootTables(kind));
    }
    let mut seen_loot = BTreeSet::new();
    for &table in spec.loot_tables {
        if !table.starts_with("surface:") || table.len() <= "surface:".len() {
            issues.push(SpecIssue::InvalidLootTablePrefix(kind));
        }
        if !seen_loot.insert(table) {
            issues.push(SpecIssue::DuplicateLootTable(kind));
        }
    }
    if !Biome::ALL
        .into_iter()
        .any(|b| biome_allowed_for_structure(kind, b))
    {
        issues.push(SpecIssue::NoAllowedBiome(kind));
    }
    let slug = kind.slug();
    let slug_ok = !slug.is_empty()
        && slug.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        && SurfaceStructureKind::from_slug(slug) == Some(kind);
    if !slug_ok {
        issues.push(SpecIssue::InvalidSlug(kind));
    }
    issues
}

/// 校验全部 12 类地表与海洋探索结构的规格，并检查 `slug` 与 `salt` 全局唯一性。
pub fn validate_all_surface_site_specs() -> Vec<SpecIssue> {
    let mut issues = Vec::new();
    let mut seen_slugs = BTreeSet::new();
    let mut seen_salts = BTreeSet::new();
    for kind in SurfaceStructureKind::ALL {
        let spec = surface_site_spec(kind);
        issues.extend(validate_surface_site_spec(&spec));
        if !seen_slugs.insert(kind.slug()) {
            issues.push(SpecIssue::DuplicateSlug(kind));
        }
        if !seen_salts.insert(kind.salt()) {
            issues.push(SpecIssue::DuplicateSalt(kind));
        }
    }
    issues
}

/// 计算两个 3D 闭区间包围盒在任意轴上的间隔（重叠时为 0）。
fn axis_gap(a_min: Coord, a_max: Coord, b_min: Coord, b_max: Coord) -> u128 {
    if a_max < b_min {
        (i128::from(b_min) - i128::from(a_max) - 1).max(0) as u128
    } else if b_max < a_min {
        (i128::from(a_min) - i128::from(b_max) - 1).max(0) as u128
    } else {
        0
    }
}

/// 判断两个 3D 闭区间包围盒是否相交。
pub fn bboxes_overlap(a: ([Coord; 3], [Coord; 3]), b: ([Coord; 3], [Coord; 3])) -> bool {
    a.0[0] <= b.1[0]
        && a.1[0] >= b.0[0]
        && a.0[1] <= b.1[1]
        && a.1[1] >= b.0[1]
        && a.0[2] <= b.1[2]
        && a.1[2] >= b.0[2]
}

/// 返回两个结构锚点在 XZ 平面上包围盒之间的最小切比雪夫间隙（饱和到 `Coord::MAX`）。
pub fn horizontal_bbox_gap(a: &SurfaceSiteAnchor, b: &SurfaceSiteAnchor) -> Coord {
    let ba = surface_site_bbox(a);
    let bb = surface_site_bbox(b);
    let gx = axis_gap(ba.0[0], ba.1[0], bb.0[0], bb.1[0]);
    let gz = axis_gap(ba.0[2], ba.1[2], bb.0[2], bb.1[2]);
    let gap = gx.max(gz);
    gap.min(Coord::MAX as u128) as Coord
}

/// 检查一组锚点是否存在 3D 包围盒重叠，或 XZ 水平间隙严格小于 `min_clearance`。
pub fn check_anchor_spacing(
    anchors: &[SurfaceSiteAnchor],
    min_clearance: Coord,
) -> Vec<SpacingViolation> {
    let mut violations = Vec::new();
    let boxes: Vec<_> = anchors.iter().map(surface_site_bbox).collect();
    for i in 0..anchors.len() {
        for j in (i + 1)..anchors.len() {
            let overlap = bboxes_overlap(boxes[i], boxes[j]);
            let xz_gap = horizontal_bbox_gap(&anchors[i], &anchors[j]);
            if overlap || (min_clearance > 0 && xz_gap < min_clearance) {
                violations.push(SpacingViolation {
                    first_index: i,
                    second_index: j,
                    first_kind: anchors[i].kind,
                    second_kind: anchors[j].kind,
                    bbox_overlaps: overlap,
                    xz_gap,
                });
            }
        }
    }
    violations
}

/// 核验单个结构锚点是否满足规格一致性、海拔规则、群系准入与露营地主题匹配。
pub fn verify_anchor_admission(
    anchor: &SurfaceSiteAnchor,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    seed: i64,
) -> Result<(), AdmissionRejection> {
    let spec = surface_site_spec(anchor.kind);
    if anchor.rotation >= 4 {
        return Err(AdmissionRejection::InvalidRotation(anchor.rotation));
    }
    if anchor.size != spec.size {
        return Err(AdmissionRejection::SizeMismatch);
    }
    if anchor.depth_below_ground != spec.depth_below_ground {
        return Err(AdmissionRejection::DepthMismatch);
    }
    if anchor.loot_tables != spec.loot_tables {
        return Err(AdmissionRejection::LootTablesMismatch);
    }
    let sampled_y = h.surface(seed, anchor.x, anchor.z);
    if sampled_y != anchor.y {
        return Err(AdmissionRejection::TerrainHeightMismatch {
            anchor_y: anchor.y,
            sampled_y,
        });
    }
    if !spec.elevation.allows(anchor.y, SEA_LEVEL) {
        return Err(AdmissionRejection::ElevationDisallowed {
            ground: anchor.y,
            sea_level: SEA_LEVEL,
        });
    }
    let biome = c.biome(seed, anchor.x, anchor.z);
    if !biome_allowed_for_structure(anchor.kind, biome) {
        return Err(AdmissionRejection::BiomeDisallowed(biome));
    }
    let expected_theme = if anchor.kind == SurfaceStructureKind::AbandonedCamp {
        CampTheme::for_biome(biome)
    } else {
        None
    };
    if anchor.camp_theme != expected_theme {
        return Err(AdmissionRejection::CampThemeMismatch {
            expected: expected_theme,
            actual: anchor.camp_theme,
        });
    }
    Ok(())
}

/// 对矩形区域 `[min, max]`（XZ）内所有 12 类结构执行确定性准入与间距审计。
pub fn audit_surface_region(
    seed: i64,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    min: [Coord; 2],
    max: [Coord; 2],
    min_clearance: Coord,
) -> PlacementAuditReport {
    let mut anchors = Vec::new();
    let mut counts_by_kind = BTreeMap::new();
    for kind in SurfaceStructureKind::ALL {
        let found = surface_anchors_in(kind, seed, h, c, min, max);
        counts_by_kind.insert(kind, found.len());
        anchors.extend(found);
    }
    anchors.sort_by_key(|a| (a.z, a.x, a.kind));
    let mut rejected_anchors = Vec::new();
    for (idx, anchor) in anchors.iter().enumerate() {
        if let Err(reason) = verify_anchor_admission(anchor, h, c, seed) {
            rejected_anchors.push((idx, anchor.kind, reason));
        }
    }
    let spacing_violations = check_anchor_spacing(&anchors, min_clearance);
    PlacementAuditReport {
        total_anchors: anchors.len(),
        counts_by_kind,
        rejected_anchors,
        spacing_violations,
    }
}
