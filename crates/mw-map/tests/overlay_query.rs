//! 地图叠加标记空间边界查询、命中拾取与视口投影测试。

use mw_coord::Coord;
use mw_map::{
    pick_badge_at, pick_marker_at, project_to_viewport, query_badges_in_bounds,
    query_markers_in_bounds, MapBounds, MarkerBadge, MarkerKind, MarkerStatus, OverlayMarker,
    Viewport,
};

#[test]
fn bounds_and_queries_handle_64bit_coords_and_radius() {
    let base_x: Coord = 10_000_000_000;
    let base_z: Coord = -10_000_000_000;
    let bounds = MapBounds::from_corners([base_x + 100, base_z + 100], [base_x, base_z]);

    let m_in = OverlayMarker::new(
        MarkerKind::Deposit,
        [base_x + 20, 12, base_z + 30],
        [200, 180, 90],
        "tin",
    );
    let m_edge = OverlayMarker::new(
        MarkerKind::FluidField,
        [base_x - 8, 5, base_z + 50],
        [40, 120, 220],
        "water",
    );
    let m_out = OverlayMarker::new(
        MarkerKind::Ruin,
        [base_x + 500, 64, base_z + 500],
        [150, 150, 150],
        "ruin",
    );
    let markers = vec![m_in.clone(), m_edge.clone(), m_out.clone()];

    let inside = query_markers_in_bounds(&markers, bounds);
    assert_eq!(inside.len(), 1);
    assert_eq!(inside[0].label, "tin");

    let badges = vec![
        MarkerBadge::new(m_in, "ore:tin", MarkerStatus::Pending, 6),
        MarkerBadge::new(m_edge, "fluid:water", MarkerStatus::Active, 10),
        MarkerBadge::new(m_out, "ruin:unknown", MarkerStatus::Depleted, 4),
    ];
    let hit_badges = query_badges_in_bounds(&badges, bounds);
    assert_eq!(hit_badges.len(), 2);
    assert!(hit_badges.iter().any(|b| b.icon == "ore:tin"));
    assert!(hit_badges.iter().any(|b| b.icon == "fluid:water"));
}

#[test]
fn pick_marker_and_badge_return_nearest_within_radius() {
    let markers = vec![
        OverlayMarker::new(MarkerKind::Deposit, [0, 10, 0], [180, 180, 180], "iron"),
        OverlayMarker::new(MarkerKind::Deposit, [10, 10, 0], [210, 160, 80], "copper"),
    ];
    let (idx, picked) = pick_marker_at(&markers, 8, 0, 5).expect("应拾取到 copper");
    assert_eq!(idx, 1);
    assert_eq!(picked.label, "copper");
    assert!(pick_marker_at(&markers, 100, 100, 5).is_none());

    let badges = vec![
        MarkerBadge::new(markers[0].clone(), "ore:iron", MarkerStatus::Pending, 4),
        MarkerBadge::new(markers[1].clone(), "ore:copper", MarkerStatus::Active, 12),
    ];
    let (bi, bpicked) = pick_badge_at(&badges, 20, 0, 2).expect("应落在 copper 半径内");
    assert_eq!(bi, 1);
    assert_eq!(bpicked.status, MarkerStatus::Active);
}

#[test]
fn viewport_bounds_and_projection() {
    let vp = Viewport::new((100.0, 200.0), 2.0, (64, 64));
    let bounds = MapBounds::from_viewport(&vp);
    assert_eq!(bounds.min_x, 36);
    assert_eq!(bounds.max_x, 164);
    assert_eq!(bounds.min_z, 136);
    assert_eq!(bounds.max_z, 264);

    assert_eq!(project_to_viewport(&vp, [100, 0, 200]), Some((32.0, 32.0)));
    assert_eq!(project_to_viewport(&vp, [500, 0, 500]), None);
}
