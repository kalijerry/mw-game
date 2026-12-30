//! 确定性槽位排布与 `i128` 精确防重叠校验。

use super::{BiomeStyle, Coord, PlanError, PlotKind, PlotSlot, Rect, StyledPlan, MIN_SLOT_GAP};
use crate::Site;
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::hash::{below, hash3};

const STYLE_PLAN_SALT: u32 = 0x484D_6268;

const TEMPLATES: [(PlotKind, Rect, [Coord; 2], u8); 7] = [
    (PlotKind::BellPlaza, Rect::new(-3, 3, -3, 3), [0, 3], 0),
    (PlotKind::Dwelling, Rect::new(-11, -6, -11, -6), [-6, -8], 2),
    (PlotKind::Dwelling, Rect::new(6, 11, -11, -6), [6, -8], 2),
    (PlotKind::Smithy, Rect::new(-12, -6, -2, 3), [-6, 0], 0),
    (PlotKind::Library, Rect::new(6, 12, -2, 4), [6, 0], 0),
    (PlotKind::Farmland, Rect::new(-11, -5, 6, 12), [-8, 6], 0),
    (PlotKind::LivestockPen, Rect::new(5, 11, 7, 12), [8, 7], 0),
];

pub(crate) fn axis_gap(a0: Coord, a1: Coord, b0: Coord, b1: Coord) -> i128 {
    let (a0, a1, b0, b1) = (
        i128::from(a0),
        i128::from(a1),
        i128::from(b0),
        i128::from(b1),
    );
    if a1 < b0 {
        b0 - a1 - 1
    } else if b1 < a0 {
        a0 - b1 - 1
    } else {
        -1
    }
}

fn rotate_pt(x: Coord, z: Coord, rot: u8) -> (Coord, Coord) {
    match rot & 3 {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    }
}

fn rotated_at(rect: Rect, ox: Coord, oz: Coord, rot: u8) -> Option<Rect> {
    let (x0, z0) = rotate_pt(rect.min_x, rect.min_z, rot);
    let (x1, z1) = rotate_pt(rect.max_x, rect.max_z, rot);
    Some(Rect::new(
        ox.checked_add(x0.min(x1))?,
        ox.checked_add(x0.max(x1))?,
        oz.checked_add(z0.min(z1))?,
        oz.checked_add(z0.max(z1))?,
    ))
}

/// 在 `center` 处生成指定风格的确定性槽位规划，并自动完成防重叠校验。
pub fn plan_hamlet(
    style: BiomeStyle,
    seed: i64,
    center: [Coord; 3],
) -> Result<StyledPlan, PlanError> {
    let rotation = below(
        hash3(seed, STYLE_PLAN_SALT, center[0], center[1], center[2]),
        4,
    ) as u8;
    let mut slots = Vec::with_capacity(TEMPLATES.len());
    let mut outer: Option<Rect> = None;
    for (idx, (kind, rect, ent, beds)) in TEMPLATES.into_iter().enumerate() {
        let bounds = rotated_at(rect, center[0], center[2], rotation)
            .ok_or(PlanError::CoordinateOverflow)?;
        let (ex, ez) = rotate_pt(ent[0], ent[1], rotation);
        let entrance = [
            center[0]
                .checked_add(ex)
                .ok_or(PlanError::CoordinateOverflow)?,
            center[2]
                .checked_add(ez)
                .ok_or(PlanError::CoordinateOverflow)?,
        ];
        outer = Some(outer.map_or(bounds, |acc| acc.union(bounds)));
        slots.push(PlotSlot {
            index: idx as u8,
            kind,
            bounds,
            floor_y: center[1],
            entrance,
            beds,
        });
    }
    let plan = StyledPlan {
        style,
        seed,
        center,
        rotation,
        slots,
        outer_bounds: outer.ok_or(PlanError::EmptyPlan)?,
    };
    validate_plan(&plan)?;
    Ok(plan)
}

/// 根据既有 [`Site`] 和气候来源生成对应的多群系村庄槽位规划。
pub fn plan_at_site(
    site: &Site,
    seed: i64,
    climate: &dyn ClimateSource,
) -> Result<StyledPlan, PlanError> {
    let style = BiomeStyle::from_climate(climate, seed, site.x, site.z);
    plan_hamlet(style, seed, [site.x, site.y, site.z])
}

/// 用 `i128` 精确运算校验规划非空、含铜钟广场、包围盒合法且任意两槽位无重叠并保留最小净间隔。
pub fn validate_plan(plan: &StyledPlan) -> Result<(), PlanError> {
    if plan.slots.is_empty() {
        return Err(PlanError::EmptyPlan);
    }
    if !plan.slots.iter().any(|s| s.kind == PlotKind::BellPlaza) {
        return Err(PlanError::MissingBellPlaza);
    }
    for s in &plan.slots {
        if !s.bounds.is_valid() {
            return Err(PlanError::InvalidBounds(s.index));
        }
    }
    let required = i128::from(MIN_SLOT_GAP);
    for i in 0..plan.slots.len() {
        for j in (i + 1)..plan.slots.len() {
            let (a, b) = (&plan.slots[i], &plan.slots[j]);
            if a.bounds.overlaps(b.bounds) {
                return Err(PlanError::SlotOverlap(a.index, b.index));
            }
            if a.bounds.chebyshev_gap(b.bounds) < required {
                return Err(PlanError::InsufficientGap(a.index, b.index, MIN_SLOT_GAP));
            }
        }
    }
    Ok(())
}
