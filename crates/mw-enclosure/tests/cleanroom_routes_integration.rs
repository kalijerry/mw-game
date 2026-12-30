#[allow(dead_code)]
mod common;

use common::Grid;
use mw_enclosure::{
    decode_diag_snapshot, encode_diag_snapshot, inspect_cleanroom, recommend_routes,
    route_comparison_table, route_meta, CircuitRouteKind as Route, CleanroomDiagSnapshot,
    CleanroomParams, CleanroomStatus as Status, DiagCodecError as ErrKind, DiagHintRecord,
    Disturbance, Partition, PollutionKind, PollutionSource, RepairAction as Act, StabilityConfig,
    StabilityPhase, StabilityState, Verdict, DIAG_CODEC_MAGIC, DIAG_CODEC_MAX_BYTES,
    DIAG_CODEC_VERSION, DIAG_MAX_TEXT_BYTES, LOW_FILTER_WARN_PCT, MAX_CLEANLINESS_MILLI,
    OPEN_DOOR_PENALTY_PCT,
};
use mw_world::{BlockPos, Coord, AIR};

fn re_sign(buf: &mut [u8]) {
    let body_len = buf.len() - 8;
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in &buf[..body_len] {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    buf[body_len..].copy_from_slice(&hash.to_le_bytes());
}

fn large_origin() -> BlockPos {
    BlockPos::new(-9_000_000_000, 128, 7_500_000_000)
}

fn box_grid(origin: BlockPos) -> (Grid, BlockPos) {
    let mut grid = Grid::default();
    grid.boxed(origin, 4, 3, 4);
    (grid, origin.offset([1, 1, 1]))
}

fn src(pos: BlockPos, kind: PollutionKind, penalty_pct: u8, note: &'static str) -> PollutionSource {
    PollutionSource {
        pos,
        kind,
        penalty_pct,
        note,
    }
}

#[test]
fn cleanroom_ready_degraded_and_failed_across_64bit_coords() {
    let origin = large_origin();
    let (mut grid, seed) = box_grid(origin);
    let formed = grid.check(seed);
    assert!(matches!(formed, Verdict::Formed(_)));

    let ready = inspect_cleanroom(&formed, &CleanroomParams::default());
    assert_eq!(ready.status, Status::Ready);
    assert!(ready.is_compliant() && ready.hints.is_empty());

    let degraded = inspect_cleanroom(
        &formed,
        &CleanroomParams {
            current_cleanliness_pct: 85,
            target_cleanliness_pct: 95,
            open_doors: vec![origin.offset([0, 1, 2])],
            filter_life_pct: LOW_FILTER_WARN_PCT - 1,
            pollution_sources: vec![src(
                origin.offset([2, 1, 1]),
                PollutionKind::ExhaustLeak,
                8,
                "排气口漏气",
            )],
            ..CleanroomParams::default()
        },
    );
    assert_eq!(degraded.status, Status::Degraded);
    assert!(!degraded.is_compliant());
    assert_eq!(degraded.projected_penalty_pct, OPEN_DOOR_PENALTY_PCT + 8);
    assert_eq!(
        degraded.all_issue_coords(),
        vec![origin.offset([0, 1, 2]), origin.offset([2, 1, 1])]
    );

    let hole = origin.offset([3, 3, 2]);
    grid.put(hole, AIR);
    let failed = inspect_cleanroom(&grid.check(seed), &CleanroomParams::default());
    assert_eq!(failed.status, Status::Failed);
    assert_eq!(failed.leak_coords, vec![hole]);
    assert!(failed
        .hints
        .iter()
        .any(|h| h.action == Act::SealLeak && h.target == Some(hole)));

    let unloaded = inspect_cleanroom(&Verdict::Unloaded(origin), &CleanroomParams::default());
    assert_eq!(
        (unloaded.hints[0].action, unloaded.hints[0].target),
        (Act::LoadChunks, Some(origin))
    );
    assert_eq!(
        inspect_cleanroom(&Verdict::BadSeed, &CleanroomParams::default()).hints[0].action,
        Act::FixSeed
    );
    let part = Partition {
        along_x: true,
        at: origin.x + 2,
    };
    assert_eq!(
        inspect_cleanroom(&Verdict::TooLarge(part), &CleanroomParams::default()).hints[0].action,
        Act::PartitionRoom
    );
}

#[test]
fn pollution_and_door_inputs_are_order_independent() {
    let origin = large_origin();
    let (grid, seed) = box_grid(origin);
    let verdict = grid.check(seed);
    let (d1, d2) = (origin.offset([0, 1, 1]), origin.offset([4, 1, 2]));
    let (m1, m2) = (origin.offset([1, 1, 0]), origin.offset([2, 1, 4]));
    let s1 = src(
        origin.offset([1, 1, 2]),
        PollutionKind::DustSource,
        60,
        "产尘设备",
    );
    let s2 = src(
        origin.offset([3, 1, 1]),
        PollutionKind::ForeignBlock,
        55,
        "异类方块",
    );

    let rep_a = inspect_cleanroom(
        &verdict,
        &CleanroomParams {
            open_doors: vec![d2, d1, d2],
            missing_doors: vec![m2, m1, m1],
            pollution_sources: vec![s2.clone(), s1.clone()],
            ..CleanroomParams::default()
        },
    );
    let rep_b = inspect_cleanroom(
        &verdict,
        &CleanroomParams {
            open_doors: vec![d1, d2],
            missing_doors: vec![m1, m2],
            pollution_sources: vec![s1, s2],
            ..CleanroomParams::default()
        },
    );
    assert_eq!(rep_a, rep_b);
    assert_eq!(rep_a.projected_penalty_pct, 100);
    let ba = encode_diag_snapshot(&CleanroomDiagSnapshot::from_report(&rep_a, None)).unwrap();
    let bb = encode_diag_snapshot(&CleanroomDiagSnapshot::from_report(&rep_b, None)).unwrap();
    assert_eq!(ba, bb);
}

#[test]
fn circuit_route_selection_tracks_cleanroom_report_boundaries() {
    assert_eq!(route_comparison_table().len(), 3);
    let si = route_meta(Route::SiliconCrystal);
    let op = route_meta(Route::Optical);
    let bio = route_meta(Route::BioCultured);
    assert!(!si.needs_vibration_isolation && op.needs_vibration_isolation);
    assert!(!op.needs_nutrient_loop && bio.needs_nutrient_loop);
    assert!(si.relative_yield_pct < op.relative_yield_pct);
    assert!(op.relative_yield_pct < bio.relative_yield_pct);

    let all = [Route::SiliconCrystal, Route::Optical, Route::BioCultured];
    assert_eq!(recommend_routes(79, true).as_slice(), &[]);
    assert_eq!(recommend_routes(80, true).as_slice(), &all[..1]);
    assert_eq!(recommend_routes(89, true).as_slice(), &all[..1]);
    assert_eq!(recommend_routes(90, true).as_slice(), &all[..2]);
    assert_eq!(recommend_routes(94, true).as_slice(), &all[..2]);
    assert_eq!(recommend_routes(95, true).as_slice(), &all[..]);
    assert_eq!(recommend_routes(100, false).as_slice(), &[]);

    let (grid, seed) = box_grid(large_origin());
    let verdict = grid.check(seed);
    let full = inspect_cleanroom(&verdict, &CleanroomParams::default());
    assert_eq!(
        recommend_routes(full.cleanliness_pct, full.power_ok).len(),
        3
    );
    let p = CleanroomParams {
        power_available_w: 500,
        power_required_w: 1000,
        ..CleanroomParams::default()
    };
    let low_power = inspect_cleanroom(&verdict, &p);
    assert!(recommend_routes(low_power.cleanliness_pct, low_power.power_ok).is_empty());
}

#[test]
fn diag_codec_roundtrip_with_stability_and_64bit_extremes() {
    let leak_a = BlockPos::new(i64::MIN / 2, -64 as Coord, 0);
    let leak_b = BlockPos::new(i64::MAX / 2, 320, -4_000_000_000 as Coord);
    let src_pos = BlockPos::new(-123_456_789_012, 12, 987_654_321_098);
    let mut state = StabilityState::new(96);
    let leak = Disturbance {
        leaking: true,
        ..Disturbance::default()
    };
    let stab = state.step(15, leak, &StabilityConfig::default());
    assert_eq!(stab.phase, StabilityPhase::Buffering);

    let report = inspect_cleanroom(
        &Verdict::Leaking(vec![leak_b, leak_a]),
        &CleanroomParams {
            current_cleanliness_pct: 87,
            target_cleanliness_pct: 95,
            open_doors: vec![src_pos],
            filter_life_pct: 40,
            power_available_w: 2000,
            power_required_w: 1500,
            pollution_sources: vec![src(
                src_pos,
                PollutionKind::UnsealedDoor,
                20,
                "密封门未闭合",
            )],
            ..CleanroomParams::default()
        },
    );
    let mut snapshot = CleanroomDiagSnapshot::from_report(&report, Some(stab));
    snapshot.hints.push(DiagHintRecord {
        action: Act::ReplaceFilter,
        target: None,
        summary: "准备更换滤网".to_owned(),
    });
    let bytes = encode_diag_snapshot(&snapshot).expect("encode extreme");
    assert_eq!(
        (&bytes[..4], bytes[4]),
        (&DIAG_CODEC_MAGIC[..], DIAG_CODEC_VERSION)
    );
    assert_eq!(bytes, encode_diag_snapshot(&snapshot).expect("re-encode"));
    assert_eq!(decode_diag_snapshot(&bytes).expect("decode"), snapshot);
}

#[test]
fn diag_codec_rejects_truncation_bad_magic_and_invalid_fields() {
    let (grid, seed) = box_grid(BlockPos::new(0, 0, 0));
    let report = inspect_cleanroom(&grid.check(seed), &CleanroomParams::default());
    let snap = CleanroomDiagSnapshot::from_report(&report, None);
    let valid = encode_diag_snapshot(&snap).expect("encode valid");

    assert_eq!(decode_diag_snapshot(&[]), Err(ErrKind::Truncated));
    let cut = &valid[..valid.len() - 1];
    assert_eq!(decode_diag_snapshot(cut), Err(ErrKind::ChecksumMismatch));
    let huge = vec![0u8; DIAG_CODEC_MAX_BYTES + 1];
    let err = ErrKind::PayloadTooLarge(huge.len());
    assert_eq!(decode_diag_snapshot(&huge), Err(err));

    let mut bad_magic = valid.clone();
    bad_magic[..4].copy_from_slice(b"NOPE");
    re_sign(&mut bad_magic);
    assert_eq!(decode_diag_snapshot(&bad_magic), Err(ErrKind::BadMagic));

    let mut bad_status = valid;
    bad_status[6] = 0xfe;
    re_sign(&mut bad_status);
    assert!(matches!(
        decode_diag_snapshot(&bad_status),
        Err(ErrKind::InvalidEnum {
            field: "status",
            value: 0xfe
        })
    ));

    let mut bad_filter = snap.clone();
    bad_filter.filter_life_pct = 101;
    assert!(matches!(
        encode_diag_snapshot(&bad_filter),
        Err(ErrKind::ValueOutOfRange {
            field: "filter_life_pct",
            value: 101
        })
    ));

    let mut bad_text = snap.clone();
    let long = "a".repeat(DIAG_MAX_TEXT_BYTES + 1);
    bad_text.hints.push(DiagHintRecord {
        action: Act::None,
        target: None,
        summary: long,
    });
    assert_eq!(encode_diag_snapshot(&bad_text), Err(ErrKind::InvalidText));

    let mut bad_milli = snap;
    let mut stab =
        StabilityState::new(100).snapshot(Disturbance::default(), &StabilityConfig::default());
    stab.cleanliness_milli = MAX_CLEANLINESS_MILLI + 1;
    bad_milli.stability = Some(stab);
    let max_plus_one = u64::from(MAX_CLEANLINESS_MILLI + 1);
    let err = encode_diag_snapshot(&bad_milli);
    assert_eq!(
        err,
        Err(ErrKind::ValueOutOfRange {
            field: "stability.cleanliness_milli",
            value: max_plus_one
        })
    );
}
