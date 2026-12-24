//! 从 `roads` 拆出：`collect_road_nodes`、`gabriel_edge_in_world`、`connector_id` 等。

use super::*;

pub(super) fn collect_road_nodes(
    ctx: &PlanCtx<'_>,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
    include_wonders: bool,
) -> Vec<PlannedSite> {
    let tiers: &[Tier] = if include_wonders {
        &[Tier::Wonder, Tier::Village, Tier::Tower]
    } else {
        &[Tier::Village, Tier::Tower]
    };
    let mut out = Vec::new();
    for &tier in tiers {
        let cell = tier.spec().cell;
        for cz in min_z.div_euclid(cell)..=max_z.div_euclid(cell) {
            for cx in min_x.div_euclid(cell)..=max_x.div_euclid(cell) {
                if let Some(s) = site_in_cell(ctx, tier, cx, cz) {
                    let [ax, az] = [s.anchor[0], s.anchor[2]];
                    if ax >= min_x && ax <= max_x && az >= min_z && az <= max_z {
                        out.push(s);
                    }
                }
            }
        }
    }
    out.sort_by_key(|s| (s.anchor[0], s.anchor[2], s.id));
    out
}

/// 严格对称地判定世界中两点 `(a, b)` 的受限加布里埃尔边是否保留（跨最多 `±2` 单元）。
pub fn gabriel_edge_in_world(
    ctx: &PlanCtx<'_>,
    a: [i64; 2],
    b: [i64; 2],
    include_wonders: bool,
) -> bool {
    if a == b || dist_sq_i128(a, b) > MAX_EDGE_LEN_SQ {
        return false;
    }
    let (mid, _, r) = gabriel_circle(a, b);
    let clamp = |v: i128| v.clamp(i128::from(i64::MIN), i128::from(i64::MAX)) as i64;
    let coords: Vec<[i64; 2]> = collect_road_nodes(
        ctx,
        clamp(mid[0] - r),
        clamp(mid[1] - r),
        clamp(mid[0] + r),
        clamp(mid[1] + r),
        include_wonders,
    )
    .into_iter()
    .map(|s| [s.anchor[0], s.anchor[2]])
    .collect();
    gabriel_edge_kept(a, b, &coords)
}

pub(crate) fn connector_id(seed: i64, key: EdgeKey) -> u64 {
    hash3_versioned(
        1,
        seed,
        ROAD_SALT,
        key.0[0].wrapping_mul(31) ^ key.1[0],
        0,
        key.0[1].wrapping_mul(31) ^ key.1[1],
    )
}

/// 查询包围盒（外扩寻路窗口）与 `[min_x, min_z, max_x, max_z]` 相交的全部连接路规划。
#[allow(clippy::too_many_arguments)]
pub fn plan_roads_in_rect(
    seed: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    ctx: &PlanCtx<'_>,
    min_x: i64,
    min_z: i64,
    max_x: i64,
    max_z: i64,
    include_wonders: bool,
) -> Vec<ConnectorPlan> {
    let reach = MAX_EDGE_LEN + WINDOW_PAD + 4;
    let nodes = collect_road_nodes(
        ctx,
        min_x.saturating_sub(reach),
        min_z.saturating_sub(reach),
        max_x.saturating_add(reach),
        max_z.saturating_add(reach),
        include_wonders,
    );
    let coords: Vec<[i64; 2]> = nodes.iter().map(|s| [s.anchor[0], s.anchor[2]]).collect();
    let mut seen = BTreeSet::new();
    let mut plans = Vec::new();
    for (i, a) in nodes.iter().enumerate() {
        let axz = coords[i];
        for (j, b) in nodes.iter().enumerate().skip(i + 1) {
            let bxz = coords[j];
            let outside = axz[0].min(bxz[0]).saturating_sub(WINDOW_PAD) > max_x
                || axz[0].max(bxz[0]).saturating_add(WINDOW_PAD) < min_x
                || axz[1].min(bxz[1]).saturating_sub(WINDOW_PAD) > max_z
                || axz[1].max(bxz[1]).saturating_add(WINDOW_PAD) < min_z;
            if outside || dist_sq_i128(axz, bxz) > MAX_EDGE_LEN_SQ {
                continue;
            }
            let key = EdgeKey::new(axz, bxz);
            if !seen.insert(key) || !gabriel_edge_kept(axz, bxz, &coords) {
                continue;
            }
            let (sa, sb) = if axz <= bxz { (*a, *b) } else { (*b, *a) };
            if let Some(plan) = plan_connector(seed, &sa, &sb, height, climate) {
                plans.push(plan);
            }
        }
    }
    plans.sort_by_key(|p| p.edge_key);
    plans
}
