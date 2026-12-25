//! 裂隙门 4×5 几何校验、圣所确定性锚点、定位器方位与 4 门座状态机测试。

use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};
use mw_mainline::{
    find_portal_around, pedestal_positions, portal_pit_cells, sanctum_anchor, sanctum_bearing,
    sanctum_chamber_bounds, void_sanctum_crystal_positions, CompassDir, PedestalOutcome,
    PedestalState, PortalAxis, PortalCell, PortalError, PortalFrame, SANCTUM_DEFAULT_Y,
    SANCTUM_MAX_DIST, SANCTUM_MIN_DIST, VOID_ARENA_CENTER,
};
use std::collections::BTreeMap;

fn build_frame(
    frame: PortalFrame,
    include_corners: [bool; 4],
    fill: PortalCell,
) -> BTreeMap<[Coord; 3], PortalCell> {
    let mut map = BTreeMap::new();
    for pos in frame.required_edge_cells().unwrap() {
        map.insert(pos, PortalCell::RiftStone);
    }
    for (pos, keep) in frame
        .corner_cells()
        .unwrap()
        .into_iter()
        .zip(include_corners)
    {
        if keep {
            map.insert(pos, PortalCell::RiftStone);
        }
    }
    for pos in frame.interior_cells().unwrap() {
        map.insert(pos, fill);
    }
    map
}

fn read_map(map: &BTreeMap<[Coord; 3], PortalCell>, pos: [Coord; 3]) -> PortalCell {
    map.get(&pos).copied().unwrap_or(PortalCell::Air)
}

#[test]
fn portal_accepts_x_and_z_with_optional_corners_and_far_coords() {
    let origins = [
        ([0, 64, 0], PortalAxis::X),
        ([-120, -32, -450], PortalAxis::Z),
        (
            [HORIZONTAL_LIMIT - 10, 12, -HORIZONTAL_LIMIT + 10],
            PortalAxis::X,
        ),
        (
            [-HORIZONTAL_LIMIT + 10, 12, HORIZONTAL_LIMIT - 10],
            PortalAxis::Z,
        ),
    ];
    for (origin, axis) in origins {
        let frame = PortalFrame { origin, axis };
        let bare = build_frame(frame, [false; 4], PortalCell::Air);
        let res = frame.validate(|p| read_map(&bare, p)).unwrap();
        assert_eq!(res.frame_blocks, 10);
        assert_eq!(res.corners_filled, 0);
        assert!(!res.already_lit);

        let full = build_frame(frame, [true, false, true, true], PortalCell::PortalFace);
        let res = frame.validate(|p| read_map(&full, p)).unwrap();
        assert_eq!(res.frame_blocks, 13);
        assert_eq!(res.corners_filled, 3);
        assert!(res.already_lit);

        for target in frame.interior_cells().unwrap() {
            let found = find_portal_around(target, |p| read_map(&bare, p)).unwrap();
            assert_eq!(found.frame, frame);
        }
    }
}

#[test]
fn portal_rejects_missing_edge_blocked_interior_and_overflow() {
    let frame = PortalFrame {
        origin: [-10, 20, -30],
        axis: PortalAxis::X,
    };
    let mut map = build_frame(frame, [true; 4], PortalCell::Air);
    let missing = frame.cell_at(0, 2).unwrap();
    map.remove(&missing);
    assert_eq!(
        frame.validate(|p| read_map(&map, p)),
        Err(PortalError::MissingFrameBlock(missing))
    );
    assert!(find_portal_around(frame.cell_at(1, 2).unwrap(), |p| read_map(&map, p)).is_none());

    let mut blocked = build_frame(frame, [false; 4], PortalCell::Air);
    let obstacle = frame.cell_at(2, 3).unwrap();
    blocked.insert(obstacle, PortalCell::Other);
    assert_eq!(
        frame.validate(|p| read_map(&blocked, p)),
        Err(PortalError::BlockedInterior(obstacle))
    );

    let overflow_frame = PortalFrame {
        origin: [Coord::MAX - 1, 0, 0],
        axis: PortalAxis::X,
    };
    assert_eq!(
        overflow_frame.validate(|_| PortalCell::RiftStone),
        Err(PortalError::CoordinateOverflow)
    );
}

#[test]
fn portal_mixed_air_and_face_is_valid_but_not_already_lit() {
    let frame = PortalFrame {
        origin: [5, 10, 5],
        axis: PortalAxis::Z,
    };
    let mut map = build_frame(frame, [false; 4], PortalCell::Air);
    map.insert(frame.cell_at(1, 1).unwrap(), PortalCell::PortalFace);
    let res = frame.validate(|p| read_map(&map, p)).unwrap();
    assert!(!res.already_lit);
}

#[test]
fn sanctum_anchor_is_deterministic_and_within_distance_band() {
    let min_sq = (SANCTUM_MIN_DIST as i128) * (SANCTUM_MIN_DIST as i128);
    let max_sq = (SANCTUM_MAX_DIST as i128) * (SANCTUM_MAX_DIST as i128);
    let mut seeds: Vec<i64> = (-250..250).collect();
    seeds.extend([i64::MIN, i64::MAX, 0, 42, -42, 123_456_789_012_345]);
    for seed in seeds {
        let a = sanctum_anchor(seed);
        let b = sanctum_anchor(seed);
        assert_eq!(a, b);
        assert_eq!(a[1], SANCTUM_DEFAULT_Y);
        let dist_sq = (a[0] as i128) * (a[0] as i128) + (a[2] as i128) * (a[2] as i128);
        assert!(
            (min_sq..=max_sq).contains(&dist_sq),
            "seed={seed} anchor={a:?}"
        );
    }
    assert_ne!(sanctum_anchor(42), sanctum_anchor(43));
}

#[test]
fn sanctum_geometry_and_void_crystals_match_contract() {
    let anchor = [-300, SANCTUM_DEFAULT_Y, 400];
    let peds = pedestal_positions(anchor);
    assert_eq!(
        peds,
        [
            [-298, 24, 400],
            [-302, 24, 400],
            [-300, 24, 402],
            [-300, 24, 398],
        ]
    );
    let pit = portal_pit_cells(anchor);
    assert_eq!(pit.len(), 9);
    assert!(pit.contains(&anchor));
    assert!(pit.contains(&[-301, 24, 399]));
    assert!(pit.contains(&[-299, 24, 401]));

    let (min_c, max_c) = sanctum_chamber_bounds(anchor);
    assert_eq!(min_c, [-305, 24, 395]);
    assert_eq!(max_c, [-295, 32, 405]);

    assert_eq!(
        void_sanctum_crystal_positions(VOID_ARENA_CENTER),
        [[12, 68, 0], [-12, 68, 0], [0, 68, 12], [0, 68, -12]]
    );
}

#[test]
fn sanctum_bearing_covers_compass_and_far_coords() {
    let anchor = [0, 24, 0];
    let cases = [
        ([0, 64, 100], CompassDir::North, 100),
        ([-100, 64, 100], CompassDir::NorthEast, 141),
        ([-100, 64, 0], CompassDir::East, 100),
        ([-100, 64, -100], CompassDir::SouthEast, 141),
        ([0, 64, -100], CompassDir::South, 100),
        ([100, 64, -100], CompassDir::SouthWest, 141),
        ([100, 64, 0], CompassDir::West, 100),
        ([100, 64, 100], CompassDir::NorthWest, 141),
        ([3, 64, -4], CompassDir::Here, 5),
    ];
    for (from, dir, dist) in cases {
        let b = sanctum_bearing(from, anchor);
        assert_eq!(b.dir, dir, "from={from:?}");
        assert_eq!(b.horizontal_dist, dist, "from={from:?}");
        assert_eq!(b.arrived, dir == CompassDir::Here);
        assert!(!b.format_hint().is_empty());
    }

    let far_from = [-HORIZONTAL_LIMIT, 64, 0];
    let far_anchor = [HORIZONTAL_LIMIT, 24, 0];
    let far = sanctum_bearing(far_from, far_anchor);
    assert_eq!(far.dir, CompassDir::East);
    assert_eq!(far.horizontal_dist, (HORIZONTAL_LIMIT as u64) * 2);
    assert_eq!(far.delta_x, coord(0) + HORIZONTAL_LIMIT * 2);
}

#[test]
fn pedestal_state_machine_is_idempotent_and_rejects_invalid() {
    let anchor = [256, 24, -256];
    let peds = pedestal_positions(anchor);
    let mut state = PedestalState::default();
    assert!(PedestalState::from_mask(0b1_0000).is_none());
    assert_eq!(state.light(4), PedestalOutcome::InvalidTarget);
    assert_eq!(
        state.light_at(anchor, anchor),
        PedestalOutcome::InvalidTarget
    );

    assert_eq!(
        state.light_at(anchor, peds[0]),
        PedestalOutcome::Lit { lit_count: 1 }
    );
    assert_eq!(state.light_at(anchor, peds[0]), PedestalOutcome::AlreadyLit);
    assert_eq!(
        state.light_at(anchor, peds[1]),
        PedestalOutcome::Lit { lit_count: 2 }
    );
    assert_eq!(
        state.light_at(anchor, peds[2]),
        PedestalOutcome::Lit { lit_count: 3 }
    );
    assert_eq!(
        state.light_at(anchor, peds[3]),
        PedestalOutcome::PortalOpened { lit_count: 4 }
    );
    assert!(state.all_lit());
    assert_eq!(state.light(3), PedestalOutcome::AlreadyLit);
}
