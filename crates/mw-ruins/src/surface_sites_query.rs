//! 地表与海洋探索结构的确定性锚点计算、跨区块矩形查询与最近点定位。
//!
//! 所有计算只依赖种子、高度来源、气候来源与 64 位世界格子坐标，
//! 不读取区块缓存、不依赖加载顺序、不使用墙钟或随机流。

use crate::surface_sites::{surface_site_spec, SurfaceSiteSpec, SurfaceStructureKind};
use crate::surface_sites_themes::{biome_allowed_for_structure, CampTheme};
use crate::{scatter, Rolls, SeededRolls, MAX_QUERY_CELLS};
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

/// 一个确定性落点的结构锚点。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceSiteAnchor {
    /// 结构类型。
    pub kind: SurfaceStructureKind,
    /// 锚点中心世界 X 坐标。
    pub x: i64,
    /// 锚点地表基准 Y 坐标。
    pub y: i64,
    /// 锚点中心世界 Z 坐标。
    pub z: i64,
    /// 未旋转前的原始尺寸 `[width_x, height_y, depth_z]`。
    pub size: [i64; 3],
    /// 地表基准面以下的地下室/地基深度。
    pub depth_below_ground: i64,
    /// 顺时针 90° 旋转次数（`0..4`）。
    pub rotation: u8,
    /// 供箱体与机关使用的稳定 64 位种子键。
    pub site_key: u64,
    /// 仅当 `kind == SurfaceStructureKind::AbandonedCamp` 时为 `Some`。
    pub camp_theme: Option<CampTheme>,
    /// 该结构关联的战利品表引用 ID 列表。
    pub loot_tables: &'static [&'static str],
}

/// 根据旋转后的尺寸计算结构在世界坐标中的闭区间包围盒 `[min, max]`。
pub fn surface_site_bbox(anchor: &SurfaceSiteAnchor) -> ([i64; 3], [i64; 3]) {
    let (sx, sz) = if anchor.rotation % 2 == 0 {
        (anchor.size[0], anchor.size[2])
    } else {
        (anchor.size[2], anchor.size[0])
    };
    let hx = sx / 2;
    let hz = sz / 2;
    let min_x = anchor.x.saturating_sub(hx);
    let max_x = min_x.saturating_add(sx.saturating_sub(1).max(0));
    let min_z = anchor.z.saturating_sub(hz);
    let max_z = min_z.saturating_add(sz.saturating_sub(1).max(0));
    let min_y = anchor.y.saturating_sub(anchor.depth_below_ground);
    let max_y = anchor
        .y
        .saturating_add(anchor.size[1].saturating_sub(1).max(0));
    ([min_x, min_y, min_z], [max_x, max_y, max_z])
}

/// 对单元 `(cx, cz)` 判定是否生成指定结构的锚点。
pub fn surface_anchor_in_cell(
    kind: SurfaceStructureKind,
    r: &dyn Rolls,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    seed: i64,
    cx: i64,
    cz: i64,
) -> Option<SurfaceSiteAnchor> {
    let spec = surface_site_spec(kind);
    let salt = kind.salt();
    let roll = |slot: u32| r.roll(salt + slot, cx, 0, cz);
    if roll(0) >= spec.present_permille || spec.max_slope < 0 || spec.cell <= 0 {
        return None;
    }
    let reach = spec.reach();
    let (x, z) = scatter(spec.cell, spec.margin, reach, cx, cz, roll(1), roll(2))?;
    let ground = h.surface(seed, x, z);
    if !spec.elevation.allows(ground, SEA_LEVEL) {
        return None;
    }
    let biome = c.biome(seed, x, z);
    if !biome_allowed_for_structure(kind, biome) {
        return None;
    }
    ground.checked_sub(spec.depth_below_ground)?;
    ground.checked_add(spec.size[1])?;
    if !slope_ok(h, seed, x, z, ground, &spec) {
        return None;
    }
    let rotation = (roll(3) % 4) as u8;
    let site_key = (0..4).fold(u64::from(salt), |acc, i| {
        acc.wrapping_mul(10000)
            .wrapping_add(u64::from(r.roll(salt + 8 + i, cx, ground, cz)))
    });
    let camp_theme = if kind == SurfaceStructureKind::AbandonedCamp {
        Some(CampTheme::for_biome(biome)?)
    } else {
        None
    };
    Some(SurfaceSiteAnchor {
        kind,
        x,
        y: ground,
        z,
        size: spec.size,
        depth_below_ground: spec.depth_below_ground,
        rotation,
        site_key,
        camp_theme,
        loot_tables: spec.loot_tables,
    })
}

fn slope_ok(
    h: &dyn HeightSource,
    seed: i64,
    x: i64,
    z: i64,
    center_y: i64,
    spec: &SurfaceSiteSpec,
) -> bool {
    let hx = (spec.size[0] / 2).max(1);
    let hz = (spec.size[2] / 2).max(1);
    let mut min_y = center_y;
    let mut max_y = center_y;
    for dx in [-hx, 0, hx] {
        for dz in [-hz, 0, hz] {
            if dx == 0 && dz == 0 {
                continue;
            }
            let (Some(sx), Some(sz)) = (x.checked_add(dx), z.checked_add(dz)) else {
                return false;
            };
            let sy = h.surface(seed, sx, sz);
            min_y = min_y.min(sy);
            max_y = max_y.max(sy);
        }
    }
    max_y.abs_diff(min_y) <= spec.max_slope as u64
}

/// 查询足迹与闭矩形 `[min, max]`（`[x, z]`）相交的全部结构锚点，按单元 `(cz, cx)` 升序返回。
pub fn surface_anchors_in(
    kind: SurfaceStructureKind,
    seed: i64,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    min: [i64; 2],
    max: [i64; 2],
) -> Vec<SurfaceSiteAnchor> {
    let spec = surface_site_spec(kind);
    let reach = spec.reach();
    if spec.cell <= 0 || min[0] > max[0] || min[1] > max[1] {
        return vec![];
    }
    let span = |lo: i64, hi: i64| {
        Some((
            lo.checked_sub(reach)?.div_euclid(spec.cell),
            hi.checked_add(reach)?.div_euclid(spec.cell),
        ))
    };
    let (Some((x0, x1)), Some((z0, z1))) = (span(min[0], max[0]), span(min[1], max[1])) else {
        return vec![];
    };
    let Some(nx) = x1.checked_sub(x0).and_then(|v| v.checked_add(1)) else {
        return vec![];
    };
    let Some(nz) = z1.checked_sub(z0).and_then(|v| v.checked_add(1)) else {
        return vec![];
    };
    if nx.saturating_mul(nz) > MAX_QUERY_CELLS {
        return vec![];
    }
    let rolls = SeededRolls { seed };
    let overlaps =
        |v: i64, lo: i64, hi: i64| v >= lo.saturating_sub(reach) && v <= hi.saturating_add(reach);
    let mut out = vec![];
    for cz in z0..=z1 {
        for cx in x0..=x1 {
            if let Some(a) = surface_anchor_in_cell(kind, &rolls, h, c, seed, cx, cz) {
                if overlaps(a.x, min[0], max[0]) && overlaps(a.z, min[1], max[1]) {
                    out.push(a);
                }
            }
        }
    }
    out
}

/// 按欧氏距离平方（128 位防溢出）查找 `origin` 周围 `max_radius` 内的最近结构锚点。
///
/// 供 `/locate` 命令与制图师探险地图检索复用；平距按 `(z, x)` 升序决胜。
pub fn locate_nearest_surface_site(
    kind: SurfaceStructureKind,
    seed: i64,
    h: &dyn HeightSource,
    c: &dyn ClimateSource,
    origin: [i64; 2],
    max_radius: i64,
) -> Option<SurfaceSiteAnchor> {
    if max_radius < 0 {
        return None;
    }
    let min = [
        origin[0].checked_sub(max_radius)?,
        origin[1].checked_sub(max_radius)?,
    ];
    let max = [
        origin[0].checked_add(max_radius)?,
        origin[1].checked_add(max_radius)?,
    ];
    let radius_sq = i128::from(max_radius) * i128::from(max_radius);
    let dist_sq = |a: &SurfaceSiteAnchor| {
        let dx = i128::from(a.x) - i128::from(origin[0]);
        let dz = i128::from(a.z) - i128::from(origin[1]);
        dx * dx + dz * dz
    };
    surface_anchors_in(kind, seed, h, c, min, max)
        .into_iter()
        .filter(|a| dist_sq(a) <= radius_sq)
        .min_by_key(|a| (dist_sq(a), a.z, a.x))
}
