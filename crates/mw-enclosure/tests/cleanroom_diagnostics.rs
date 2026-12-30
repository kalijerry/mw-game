#[allow(dead_code)]
mod common;

use mw_enclosure::{
    inspect_cleanroom, recommend_routes, route_comparison_table, route_meta, CircuitRouteKind,
    CleanroomParams, CleanroomStatus, Disturbance, PollutionKind, PollutionSource, RepairAction,
    StabilityConfig, StabilityPhase, StabilityState, Verdict, CIRCUIT_ROUTES,
};
use mw_world::{BlockPos, Coord, AIR};

use common::{p, Grid};

#[test]
fn fully_compliant_cleanroom_reports_ready() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 4, 3, 4);
    let verdict = g.check(p(1, 1, 1));
    assert!(matches!(verdict, Verdict::Formed(_)));

    let report = inspect_cleanroom(&verdict, &CleanroomParams::default());
    assert_eq!(report.status, CleanroomStatus::Ready);
    assert!(report.is_compliant());
    assert!(report.power_ok);
    assert!(report.filter_present);
    assert_eq!(report.filter_life_pct, 100);
    assert_eq!(report.cleanliness_pct, 100);
    assert_eq!(report.projected_penalty_pct, 0);
    assert!(report.leak_coords.is_empty());
    assert!(report.hints.is_empty());
    assert!(report.all_issue_coords().is_empty());
}

#[test]
fn single_cell_leak_reports_exact_64bit_coord() {
    let mut g = Grid::default();
    let origin = BlockPos::new(5_000_000_000 as Coord, 64 as Coord, -5_000_000_000 as Coord);
    g.boxed(origin, 3, 3, 3);
    // 在顶盖凿开一格（避开起点列），验证单格漏气精确报出该 64 位坐标。
    let hole = origin.offset([2, 3, 1]);
    g.put(hole, AIR);

    let verdict = g.check(origin.offset([1, 1, 1]));
    let report = inspect_cleanroom(&verdict, &CleanroomParams::default());
    assert_eq!(report.status, CleanroomStatus::Failed);
    assert!(!report.is_compliant());
    assert_eq!(report.leak_coords, vec![hole]);
    assert!(report
        .hints
        .iter()
        .any(|h| h.action == RepairAction::SealLeak && h.target == Some(hole)));
    assert_eq!(report.all_issue_coords(), vec![hole]);
}

#[test]
fn missing_door_power_filter_and_pollution_are_diagnosed() {
    let mut g = Grid::default();
    g.boxed(p(0, 0, 0), 3, 3, 3);
    let verdict = g.check(p(1, 1, 1));

    let missing_door = p(0, 0, 1);
    let open_door = p(3, 0, 1);
    let dust = p(1, 1, 2);
    let params = CleanroomParams {
        current_cleanliness_pct: 88,
        target_cleanliness_pct: 95,
        open_doors: vec![open_door],
        missing_doors: vec![missing_door],
        filter_present: true,
        filter_life_pct: 12,
        power_supplied: true,
        power_available_w: 600,
        power_required_w: 1000,
        pollution_sources: vec![PollutionSource {
            pos: dust,
            kind: PollutionKind::DustSource,
            penalty_pct: 10,
            note: "移除产尘设备或加装隔离罩",
        }],
    };

    let report = inspect_cleanroom(&verdict, &params);
    assert_eq!(report.status, CleanroomStatus::Failed);
    assert!(!report.power_ok);
    assert_eq!(report.missing_door_coords, vec![missing_door]);
    assert_eq!(report.open_door_coords, vec![open_door]);
    assert_eq!(report.filter_life_pct, 12);
    assert_eq!(report.projected_penalty_pct, 15);
    assert_eq!(
        report.all_issue_coords(),
        vec![missing_door, dust, open_door]
    );

    let actions: Vec<_> = report.hints.iter().map(|h| h.action).collect();
    assert!(actions.contains(&RepairAction::InstallDoor));
    assert!(actions.contains(&RepairAction::CloseDoor));
    assert!(actions.contains(&RepairAction::ReplaceFilter));
    assert!(actions.contains(&RepairAction::RestorePower));
    assert!(actions.contains(&RepairAction::RemovePollution));
}

#[test]
fn brief_door_open_buffers_then_recovers() {
    let config = StabilityConfig::default();
    let mut state = StabilityState::new(100);
    let door_open = Disturbance {
        door_open: true,
        ..Disturbance::default()
    };

    // 开门 40 刻（2 秒）：仍在 100 刻缓冲内，只扣减洁净度，不判失稳。
    let snap = state.step(40, door_open, &config);
    assert_eq!(snap.phase, StabilityPhase::Buffering);
    assert_eq!(snap.cleanliness_pct, 90);
    assert_eq!(snap.hint, RepairAction::CloseDoor);
    assert!(snap.countdown_ticks.is_some_and(|t| t > 0 && t <= 60));

    // 关门恢复 50 刻：洁净度回满，恢复 Stable，倒计时清空。
    let recovered = state.step(50, Disturbance::default(), &config);
    assert_eq!(recovered.phase, StabilityPhase::Stable);
    assert_eq!(recovered.cleanliness_pct, 100);
    assert_eq!(recovered.countdown_ticks, None);
    assert_eq!(recovered.hint, RepairAction::None);
}

#[test]
fn prolonged_outage_destabilizes_and_step_size_is_invariant() {
    let config = StabilityConfig::default();
    let outage = Disturbance {
        power_lost: true,
        ..Disturbance::default()
    };

    let mut whole = StabilityState::new(100);
    let mut chunked = StabilityState::new(100);

    let snap_whole = whole.step(60, outage, &config);
    let mut snap_chunked = chunked.snapshot(outage, &config);
    for _ in 0..6 {
        snap_chunked = chunked.step(10, outage, &config);
    }
    assert_eq!(whole, chunked);
    assert_eq!(snap_whole, snap_chunked);
    assert_eq!(snap_whole.phase, StabilityPhase::Destabilized);
    assert_eq!(snap_whole.countdown_ticks, Some(0));
    assert_eq!(snap_whole.hint, RepairAction::RestorePower);
}

#[test]
fn circuit_routes_metadata_is_complete_and_ordered() {
    let table = route_comparison_table();
    assert_eq!(table.len(), 3);
    assert_eq!(table, &CIRCUIT_ROUTES);

    for meta in table {
        assert!(!meta.name.is_empty());
        assert!(!meta.summary.is_empty());
        assert!(!meta.env_notes.is_empty());
        assert!(meta.min_cleanliness_pct > 0 && meta.min_cleanliness_pct <= 100);
        assert!(meta.relative_yield_pct >= 100);
        assert!(meta.complexity_stars >= 1 && meta.complexity_stars <= 5);
        assert_eq!(route_meta(meta.kind), meta);
    }

    assert!(recommend_routes(75, true).is_empty());
    assert!(recommend_routes(100, false).is_empty());
    assert_eq!(
        recommend_routes(85, true),
        vec![CircuitRouteKind::SiliconCrystal]
    );
    assert_eq!(
        recommend_routes(92, true),
        vec![CircuitRouteKind::SiliconCrystal, CircuitRouteKind::Optical]
    );
    assert_eq!(
        recommend_routes(96, true),
        vec![
            CircuitRouteKind::SiliconCrystal,
            CircuitRouteKind::Optical,
            CircuitRouteKind::BioCultured,
        ]
    );
}
