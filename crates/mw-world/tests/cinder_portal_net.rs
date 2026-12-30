//! 炽隙 1:8 传送门框几何校验与双向配对缓存账本的确定性集成测试。

use mw_world::cinder_portal_net::{
    is_valid_portal_size, validate_portal_frame, PortalAxis, PortalEndpoint, PortalFrame,
    PortalFrameError, PortalLedger, PORTAL_MAX_OUTER_HEIGHT, PORTAL_MAX_OUTER_WIDTH,
    PORTAL_MIN_OUTER_HEIGHT, PORTAL_MIN_OUTER_WIDTH,
};
use mw_world::cinder_travel::TravelDimension;
use mw_world::coords::{BlockPos, Coord};

const fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

const fn frame(
    origin: BlockPos,
    axis: PortalAxis,
    outer_width: Coord,
    outer_height: Coord,
) -> PortalFrame {
    PortalFrame {
        origin,
        axis,
        outer_width,
        outer_height,
    }
}

fn frame_border_without_corners(frame: PortalFrame) -> Vec<BlockPos> {
    let mut out = Vec::new();
    let (max_u, max_v) = (frame.outer_width - 1, frame.outer_height - 1);
    for v in 0..frame.outer_height {
        for u in 0..frame.outer_width {
            let on_u = u == 0 || u == max_u;
            let on_v = v == 0 || v == max_v;
            if (on_u || on_v) && !(on_u && on_v) {
                out.push(frame.checked_block_at(u, v).unwrap());
            }
        }
    }
    out
}

#[test]
fn frame_size_bounds_and_corners_optional() {
    assert!(!is_valid_portal_size(PORTAL_MIN_OUTER_WIDTH - 1, 5));
    assert!(!is_valid_portal_size(4, PORTAL_MIN_OUTER_HEIGHT - 1));
    assert!(!is_valid_portal_size(PORTAL_MAX_OUTER_WIDTH + 1, 5));
    assert!(!is_valid_portal_size(4, PORTAL_MAX_OUTER_HEIGHT + 1));

    let min_x = frame(pos(10, 64, -20), PortalAxis::X, 4, 5);
    let min_border = frame_border_without_corners(min_x);
    assert_eq!(min_x.inner_width(), 2);
    assert_eq!(min_x.inner_height(), 3);
    assert_eq!(min_x.checked_anchor(), Some(pos(12, 65, -20)));
    assert!(min_x.contains_interior(pos(11, 65, -20)));
    assert!(!min_x.contains_interior(pos(10, 65, -20)));
    assert!(!min_x.contains_interior(pos(11, 64, -20)));
    assert_eq!(
        validate_portal_frame(min_x, |p| min_border.contains(&p), |_| true),
        Ok(min_x)
    );

    let max_z = frame(
        pos(-50, 12, 100),
        PortalAxis::Z,
        PORTAL_MAX_OUTER_WIDTH,
        PORTAL_MAX_OUTER_HEIGHT,
    );
    let max_border = frame_border_without_corners(max_z);
    assert_eq!(max_z.inner_width(), 21);
    assert_eq!(max_z.inner_height(), 21);
    assert!(max_z.contains_interior(pos(-50, 20, 110)));
    assert_eq!(
        validate_portal_frame(max_z, |p| max_border.contains(&p), |_| true),
        Ok(max_z)
    );
}

#[test]
fn frame_rejects_invalid_size_missing_edge_blocked_interior_and_overflow() {
    let tiny = frame(pos(0, 0, 0), PortalAxis::X, 3, 5);
    assert_eq!(
        validate_portal_frame(tiny, |_| true, |_| true),
        Err(PortalFrameError::InvalidSize(3, 5))
    );

    let f = frame(pos(0, 64, 0), PortalAxis::X, 4, 5);
    let missing = pos(1, 64, 0);
    assert_eq!(
        validate_portal_frame(f, |p| p != missing, |_| true),
        Err(PortalFrameError::MissingFrameBlock(missing))
    );

    let blocked = pos(2, 66, 0);
    assert_eq!(
        validate_portal_frame(f, |_| true, |p| p != blocked),
        Err(PortalFrameError::BlockedInterior(blocked))
    );

    let overflow = frame(pos(Coord::MAX - 1, 64, 0), PortalAxis::X, 4, 5);
    assert_eq!(
        validate_portal_frame(overflow, |_| true, |_| true),
        Err(PortalFrameError::CoordOverflow)
    );
}

#[test]
fn ledger_bidirectional_800_to_100_and_invalidation() {
    let mut ledger = PortalLedger::new();
    let ow_a = ledger
        .register(
            TravelDimension::Overworld,
            frame(pos(-2, 63, 0), PortalAxis::X, 4, 5),
        )
        .unwrap();
    let ow_b = ledger
        .register(
            TravelDimension::Overworld,
            frame(pos(798, 63, 0), PortalAxis::X, 4, 5),
        )
        .unwrap();
    let cr_a = ledger
        .register(
            TravelDimension::CinderRift,
            frame(pos(-2, 63, 0), PortalAxis::X, 4, 5),
        )
        .unwrap();
    let cr_b = ledger
        .register(
            TravelDimension::CinderRift,
            frame(pos(98, 63, 0), PortalAxis::X, 4, 5),
        )
        .unwrap();
    assert_eq!(ow_a.anchor, pos(0, 64, 0));
    assert_eq!(ow_b.anchor, pos(800, 64, 0));
    assert_eq!(cr_a.anchor, pos(0, 64, 0));
    assert_eq!(cr_b.anchor, pos(100, 64, 0));
    assert_eq!(ledger.len(), 4);

    assert_eq!(
        ledger.resolve_pair(ow_a, TravelDimension::CinderRift),
        Ok(Some(cr_a))
    );
    assert_eq!(
        ledger.resolve_pair(ow_b, TravelDimension::CinderRift),
        Ok(Some(cr_b))
    );
    assert_eq!(ledger.get(cr_a).unwrap().linked, Some(ow_a));
    assert_eq!(ledger.get(cr_b).unwrap().linked, Some(ow_b));

    // 注销对端后自动清除反向缓存
    assert!(ledger.remove(cr_b).is_some());
    assert_eq!(ledger.get(ow_b).unwrap().linked, None);
    assert_eq!(
        ledger.resolve_pair(ow_b, TravelDimension::CinderRift),
        Ok(None)
    );

    // 重新登记后通过 rebuild_links 恢复双向配对
    let cr_b_new = ledger
        .register(
            TravelDimension::CinderRift,
            frame(pos(102, 63, 0), PortalAxis::Z, 4, 5),
        )
        .unwrap();
    assert_eq!(ledger.rebuild_links(), 2);
    assert_eq!(ledger.get(ow_a).unwrap().linked, Some(cr_a));
    assert_eq!(ledger.get(ow_b).unwrap().linked, Some(cr_b_new));
    assert_eq!(ledger.get(cr_b_new).unwrap().linked, Some(ow_b));

    ledger.invalidate_link(ow_a);
    assert_eq!(ledger.get(ow_a).unwrap().linked, None);
    assert_eq!(ledger.get(cr_a).unwrap().linked, None);
}

#[test]
fn ledger_deterministic_across_insertion_orders_and_extreme_coords() {
    let base: Coord = 1_000_000_000_000;
    let ow = frame(pos(base * 8 - 2, 63, -2), PortalAxis::X, 4, 5);
    let c1 = frame(pos(base + 1, 63, 4), PortalAxis::X, 4, 5);
    let c2 = frame(pos(base - 5, 63, -4), PortalAxis::X, 4, 5);

    let mut l1 = PortalLedger::new();
    let e_ow1 = l1.register(TravelDimension::Overworld, ow).unwrap();
    l1.register(TravelDimension::CinderRift, c1).unwrap();
    let e_c2_1 = l1.register(TravelDimension::CinderRift, c2).unwrap();

    let mut l2 = PortalLedger::new();
    l2.register(TravelDimension::CinderRift, c2).unwrap();
    l2.register(TravelDimension::CinderRift, c1).unwrap();
    let e_ow2 = l2.register(TravelDimension::Overworld, ow).unwrap();

    assert_eq!(l1.rebuild_links(), 1);
    assert_eq!(l2.rebuild_links(), 1);
    assert_eq!(l1.get(e_ow1).unwrap().linked, Some(e_c2_1));
    assert_eq!(l1.get(e_ow1).unwrap().linked, l2.get(e_ow2).unwrap().linked);

    let missing = PortalEndpoint {
        dim: TravelDimension::Overworld,
        anchor: pos(0, 0, 0),
    };
    assert_eq!(
        l1.resolve_pair(missing, TravelDimension::CinderRift),
        Ok(None)
    );
    assert!(l1
        .find_nearest(
            TravelDimension::Overworld,
            pos(0, 64, 0),
            TravelDimension::Other(9)
        )
        .is_err());
}
