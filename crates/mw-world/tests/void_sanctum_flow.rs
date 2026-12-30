use mw_world::void_sanctum::{
    is_pos_in_outer_island_zone, resummon_pillar_positions, ResummonError, SANCTUM_MAX_OUTER_GATES,
    SANCTUM_OUTER_ISLAND_MIN_RADIUS, SANCTUM_OUTER_TARGET_DEFAULT_Y,
};
use mw_world::void_sanctum_flow::{
    GateDirection, GateError, SanctumFlow, SanctumFlowError, SanctumLayout,
};
use mw_world::{BlockPos, Coord, HORIZONTAL_LIMIT};

#[test]
fn initial_state_and_first_kill_idempotent_settlement() {
    let center = BlockPos::new(0, 64, 0);
    let mut flow = SanctumFlow::new(center);

    assert!(flow.is_warden_active());
    assert_eq!(flow.active_run_id(), Some(1));
    assert_eq!(flow.unlocked_gates(), 0);
    assert!(!flow.is_gate_unlocked(0));
    assert!(!flow.ledger().first_clear_done());

    let first = flow.record_warden_defeat().expect("first defeat succeeds");
    assert!(first.is_first_clear);
    assert_eq!(first.unlocked_gate_index, Some(0));
    assert_eq!(first.total_clears, 1);
    assert_eq!(first.unlocked_gates, 1);
    assert!(!flow.is_warden_active());
    assert_eq!(flow.active_run_id(), None);
    assert!(flow.is_gate_unlocked(0));
    assert!(!flow.is_gate_unlocked(1));
    assert_eq!(flow.ledger().first_clear_run_id(), Some(1));

    // 重复结算必须被拒绝且状态不变。
    assert_eq!(
        flow.record_warden_defeat(),
        Err(SanctumFlowError::WardenNotActive)
    );
    assert_eq!(flow.ledger().total_clears(), 1);
    assert_eq!(flow.unlocked_gates(), 1);
}

#[test]
fn dormant_start_requires_resummon_before_defeat() {
    let center = BlockPos::new(12, 70, -8);
    let mut flow = SanctumFlow::with_layout(SanctumLayout::default_at(center), false);

    assert!(!flow.is_warden_active());
    assert_eq!(flow.active_run_id(), None);
    assert_eq!(
        flow.record_warden_defeat(),
        Err(SanctumFlowError::WardenNotActive)
    );

    let pillars = resummon_pillar_positions(center);
    let run_id = flow.try_resummon(&pillars).expect("valid resummon");
    assert_eq!(run_id, 1);
    assert!(flow.is_warden_active());
    assert_eq!(flow.active_run_id(), Some(1));
}

#[test]
fn resummon_validates_active_state_and_pillar_positions() {
    let center = BlockPos::new(0, 64, 0);
    let ring = resummon_pillar_positions(center);
    let mut flow = SanctumFlow::new(center);

    // 首领在场时拒绝重召。
    assert_eq!(flow.try_resummon(&ring), Err(ResummonError::AlreadyActive));

    flow.record_warden_defeat().expect("initial defeat");

    // 数量错误、重复、高度偏差、位置偏移均被拒绝且保持非活跃态。
    assert_eq!(
        flow.try_resummon(&ring[..3]),
        Err(ResummonError::WrongPillarCount {
            expected: 4,
            got: 3
        })
    );
    let dup = [ring[0], ring[1], ring[2], ring[0]];
    assert_eq!(
        flow.try_resummon(&dup),
        Err(ResummonError::DuplicatePillar(ring[0]))
    );
    let wrong_y = BlockPos::new(ring[3].x, ring[3].y + 2, ring[3].z);
    assert_eq!(
        flow.try_resummon(&[ring[0], ring[1], ring[2], wrong_y]),
        Err(ResummonError::WrongHeight {
            expected: center.y,
            got: wrong_y.y
        })
    );
    let off = BlockPos::new(ring[3].x + 1, ring[3].y, ring[3].z);
    assert_eq!(
        flow.try_resummon(&[ring[0], ring[1], ring[2], off]),
        Err(ResummonError::MisalignedPillar(off))
    );
    assert!(!flow.is_warden_active());
    assert_eq!(flow.active_run_id(), None);

    // 逆序摆放合法晶柱可通过并递增场次编号。
    let reversed = [ring[3], ring[2], ring[1], ring[0]];
    let next_run = flow.try_resummon(&reversed).expect("reversed ring ok");
    assert_eq!(next_run, 2);
    assert!(flow.is_warden_active());
    assert_eq!(flow.active_run_id(), Some(2));
}

#[test]
fn full_cycle_caps_unlocked_gates_at_twenty_and_preserves_first_clear() {
    let center = BlockPos::new(0, 64, 0);
    let ring = resummon_pillar_positions(center);
    let mut flow = SanctumFlow::new(center);

    let first = flow.record_warden_defeat().expect("clear 1");
    assert!(first.is_first_clear);
    assert_eq!(first.unlocked_gate_index, Some(0));

    for expected_run in 2..=(SANCTUM_MAX_OUTER_GATES as u64) {
        let run_id = flow.try_resummon(&ring).expect("resummon");
        assert_eq!(run_id, expected_run);
        let rec = flow.record_warden_defeat().expect("defeat");
        assert!(!rec.is_first_clear);
        assert_eq!(rec.unlocked_gate_index, Some((expected_run - 1) as usize));
        assert_eq!(rec.total_clears, expected_run);
        assert_eq!(rec.unlocked_gates, expected_run as usize);
        assert_eq!(flow.ledger().first_clear_run_id(), Some(1));
    }

    // 第 21 次击败不再解锁新折跃门，仍记录累计击败数。
    let run_21 = flow.try_resummon(&ring).expect("resummon 21");
    assert_eq!(run_21, 21);
    let overflow = flow.record_warden_defeat().expect("clear 21");
    assert!(!overflow.is_first_clear);
    assert_eq!(overflow.unlocked_gate_index, None);
    assert_eq!(overflow.total_clears, 21);
    assert_eq!(overflow.unlocked_gates, SANCTUM_MAX_OUTER_GATES);
    assert!(!flow.is_gate_unlocked(SANCTUM_MAX_OUTER_GATES));
}

#[test]
fn outer_gate_bidirectional_transfer_and_error_rejections() {
    let center = BlockPos::new(0, 64, 0);
    let ring = resummon_pillar_positions(center);
    let mut flow = SanctumFlow::new(center);

    // 越界优先于未解锁。
    assert_eq!(
        flow.query_gate_transfer(SANCTUM_MAX_OUTER_GATES, GateDirection::ToOuterIsland),
        Err(GateError::SlotOutOfRange {
            slot: SANCTUM_MAX_OUTER_GATES,
            max: SANCTUM_MAX_OUTER_GATES
        })
    );
    // 尚未通关时 0 号门锁定。
    assert_eq!(
        flow.query_gate_transfer(0, GateDirection::ToOuterIsland),
        Err(GateError::GateLocked {
            slot: 0,
            unlocked: 0
        })
    );

    flow.record_warden_defeat().expect("unlock slot 0");
    let outbound = flow
        .query_gate_transfer(0, GateDirection::ToOuterIsland)
        .expect("outbound slot 0");
    let inbound = flow
        .query_gate_transfer(0, GateDirection::ToMainIsland)
        .expect("inbound slot 0");

    assert_eq!(outbound.slot, 0);
    assert_eq!(outbound.direction, GateDirection::ToOuterIsland);
    assert_eq!(inbound.direction, GateDirection::ToMainIsland);
    assert_eq!(outbound.source, inbound.destination);
    assert_eq!(outbound.destination, inbound.source);
    assert!(is_pos_in_outer_island_zone(outbound.destination));
    assert_eq!(outbound.destination.y, SANCTUM_OUTER_TARGET_DEFAULT_Y);
    assert_eq!(
        flow.gate_endpoints(0),
        Ok((outbound.source, outbound.destination))
    );

    // 仅解锁 1 扇门时，1 号门仍不可传送。
    assert_eq!(
        flow.query_gate_transfer(1, GateDirection::ToMainIsland),
        Err(GateError::GateLocked {
            slot: 1,
            unlocked: 1
        })
    );

    // 解锁 1 号门后可双向传送。
    flow.try_resummon(&ring).expect("resummon for slot 1");
    flow.record_warden_defeat().expect("unlock slot 1");
    let (main_1, outer_1) = flow.gate_endpoints(1).expect("slot 1 endpoints");
    assert_ne!(main_1, outbound.source);
    assert_ne!(outer_1, outbound.destination);
    assert!(is_pos_in_outer_island_zone(outer_1));
}

#[test]
fn invalid_layout_and_extreme_coords_are_handled_safely() {
    let bad_ring = SanctumLayout {
        gate_center: BlockPos::new(0, 64, 0),
        gate_ring_radius: 0,
        outer_target_radius: SANCTUM_OUTER_ISLAND_MIN_RADIUS,
        outer_target_y: 64,
    };
    let mut flow_bad_ring = SanctumFlow::with_layout(bad_ring, true);
    flow_bad_ring.record_warden_defeat().expect("defeat");
    assert_eq!(
        flow_bad_ring.query_gate_transfer(0, GateDirection::ToOuterIsland),
        Err(GateError::InvalidGeometry)
    );

    let bad_target = SanctumLayout {
        gate_center: BlockPos::new(0, 64, 0),
        gate_ring_radius: 96,
        outer_target_radius: SANCTUM_OUTER_ISLAND_MIN_RADIUS - 1,
        outer_target_y: 64,
    };
    let mut flow_bad_target = SanctumFlow::with_layout(bad_target, true);
    flow_bad_target.record_warden_defeat().expect("defeat");
    assert_eq!(
        flow_bad_target.query_gate_transfer(0, GateDirection::ToMainIsland),
        Err(GateError::InvalidGeometry)
    );

    let edge_center = BlockPos::new(HORIZONTAL_LIMIT, 64 as Coord, -HORIZONTAL_LIMIT);
    let mut edge_flow = SanctumFlow::new(edge_center);
    edge_flow.record_warden_defeat().expect("edge defeat");
    let (main_edge, outer_edge) = edge_flow.gate_endpoints(0).expect("edge endpoints");
    assert!(main_edge.x >= -HORIZONTAL_LIMIT && main_edge.x <= HORIZONTAL_LIMIT);
    assert!(main_edge.z >= -HORIZONTAL_LIMIT && main_edge.z <= HORIZONTAL_LIMIT);
    assert!(is_pos_in_outer_island_zone(outer_edge));
}
