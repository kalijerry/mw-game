//! 封闭体扫描、缺口检测、内部与外壳摘要、稳定性状态机及诊断编解码接线集成测试。

use std::collections::BTreeMap;

use mw_enclosure::{
    check, decode_diag_snapshot, digest, encode_diag_snapshot, inspect_cleanroom,
    CleanroomDiagSnapshot, CleanroomParams, CleanroomStatus, DiagCodecError, Disturbance, Interior,
    Limits, PollutionKind, PollutionSource, RepairAction, Run, Scan, Shell, StabilityConfig,
    StabilityPhase, StabilityState, Verdict, DIAG_CODEC_MAX_BYTES, DIAG_MAX_COORDS,
    DIAG_MAX_TEXT_BYTES, MAX_CLEANLINESS_MILLI, MAX_GAPS,
};
use mw_world::{BlockAccess, BlockId, BlockPos, Coord, AIR};

const WALL: BlockId = BlockId(1);
const DOOR_CLOSED: BlockId = BlockId(2);
const DOOR_OPEN: BlockId = BlockId(3);

fn classify(id: BlockId) -> Shell {
    match id {
        WALL => Shell::Wall,
        DOOR_CLOSED | DOOR_OPEN => Shell::Door,
        _ => Shell::Open,
    }
}

fn pos(x: Coord, y: Coord, z: Coord) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn far_origin() -> BlockPos {
    pos(9_000_000_000, 128, -9_000_000_000)
}

#[derive(Default)]
struct World {
    blocks: BTreeMap<BlockPos, BlockId>,
    unloaded: Option<BlockPos>,
}

impl BlockAccess for World {
    fn block(&self, at: BlockPos) -> Option<BlockId> {
        (self.unloaded != Some(at)).then(|| self.blocks.get(&at).copied().unwrap_or(AIR))
    }
}

impl World {
    fn put(&mut self, at: BlockPos, id: BlockId) {
        self.blocks.insert(at, id);
    }

    fn boxed(&mut self, o: BlockPos, w: Coord, h: Coord, d: Coord) {
        for x in -1..=w {
            for y in -1..=h {
                for z in -1..=d {
                    if x == -1 || x == w || y == -1 || y == h || z == -1 || z == d {
                        self.put(pos(o.x + x, o.y + y, o.z + z), WALL);
                    }
                }
            }
        }
    }
}

fn re_sign(buf: &mut [u8]) {
    let body_len = buf.len() - 8;
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &b in &buf[..body_len] {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    buf[body_len..].copy_from_slice(&hash.to_le_bytes());
}

fn drive_scan(world: &World, seed: BlockPos, limits: Limits, budget: u64) -> (Scan, Verdict) {
    let mut scan = Scan::new(seed, limits);
    assert_eq!(scan.step(world, classify, 0), (0, None));
    loop {
        if let (_, Some(verdict)) = scan.step(world, classify, budget) {
            return (scan, verdict);
        }
    }
}

#[test]
fn stepped_scan_matches_oneshot_interior_runs_and_shell_digest_at_far_coord() {
    let o = far_origin();
    let mut w = World::default();
    w.boxed(o, 4, 3, 5);
    let door_a = pos(o.x + 4, o.y, o.z + 2);
    let door_b = pos(o.x - 1, o.y + 1, o.z + 4);
    w.put(door_a, DOOR_CLOSED);
    w.put(door_b, DOOR_OPEN);

    let seed = pos(o.x + 1, o.y + 1, o.z + 1);
    let one_shot = check(&w, classify, seed, Limits::default());
    let (scan, stepped) = drive_scan(&w, seed, Limits::default(), 5);
    assert_eq!(stepped, one_shot);
    let Verdict::Formed(formed) = stepped else {
        panic!("预期成形，实际：{stepped:?}");
    };
    assert_eq!(formed.doors, vec![door_b, door_a]);
    assert_eq!(
        (formed.interior.cells(), formed.interior.columns()),
        (60, 20)
    );
    assert_eq!(
        formed.interior.bounds(),
        Some((o, pos(o.x + 3, o.y + 2, o.z + 4)))
    );

    let mut runs: Vec<Run> = formed.interior.runs().collect();
    runs.reverse();
    let rebuilt = Interior::from_runs(runs);
    assert_eq!(rebuilt, formed.interior);
    assert_eq!(rebuilt.column(o.x, o.z), &[(o.y, o.y + 2)]);
    assert!(rebuilt.contains(seed) && !rebuilt.contains(door_a));
    assert!(scan.touches(door_a) && !scan.touches(pos(o.x + 10, o.y, o.z + 10)));
    assert_eq!(digest(&w, &rebuilt, classify), Some(formed.digest));

    w.unloaded = Some(door_a);
    assert_eq!(digest(&w, &rebuilt, classify), None);
    w.unloaded = None;
    w.put(door_a, WALL);
    assert_ne!(digest(&w, &rebuilt, classify), Some(formed.digest));
}

#[test]
fn gap_cap_ordering_touches_and_z_partition_at_far_coord() {
    let o = far_origin();
    let mut wide = World::default();
    wide.boxed(o, 70, 3, 5);
    for x in 0..70_i64 {
        wide.put(pos(o.x + x, o.y + 3, o.z), AIR);
    }
    let seed = pos(o.x + 35, o.y + 1, o.z + 2);
    let (scan, verdict) = drive_scan(&wide, seed, Limits::default(), 32);
    let Verdict::Leaking(gaps) = verdict else {
        panic!("预期漏气，实际：{verdict:?}");
    };
    assert_eq!(gaps.len(), MAX_GAPS);
    assert!(gaps.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(scan.touches(pos(gaps[0].x, gaps[0].y + 50, gaps[0].z)));

    let mut tall_z = World::default();
    tall_z.boxed(o, 4, 3, 20);
    let limits = Limits {
        max_cells: 120,
        ..Limits::default()
    };
    let Verdict::TooLarge(part) = check(&tall_z, classify, o, limits) else {
        panic!("预期超限");
    };
    assert!(!part.along_x && part.at >= o.z && part.at <= o.z + 19);
}

#[test]
fn stability_priority_recovery_and_diag_codec_wiring() {
    let cfg = StabilityConfig::default();
    let combo = Disturbance {
        door_open: true,
        power_lost: true,
        leaking: true,
    };
    let no_leak = Disturbance {
        leaking: false,
        ..combo
    };
    assert_eq!(combo.top_hint(), RepairAction::SealLeak);
    assert_eq!(no_leak.top_hint(), RepairAction::RestorePower);
    let (mut whole, mut split) = (StabilityState::new(100), StabilityState::new(100));
    let snap_whole = whole.step(12, combo, &cfg);
    split.step(0, combo, &cfg);
    split.step(5, combo, &cfg);
    let snap_split = split.step(7, combo, &cfg);
    assert_eq!((whole, snap_whole), (split, snap_split));
    assert_eq!(
        (snap_whole.phase, snap_whole.hint),
        (StabilityPhase::Buffering, RepairAction::SealLeak)
    );
    assert_eq!(snap_whole.countdown_ticks, Some(5));
    let destab = split.step(20, combo, &cfg);
    assert_eq!(
        (destab.phase, destab.countdown_ticks),
        (StabilityPhase::Destabilized, Some(0))
    );
    let mut rec_state = split;
    let rec = rec_state.step(10, Disturbance::default(), &cfg);
    let ok = rec_state.step(80, Disturbance::default(), &cfg);
    assert_eq!(
        (rec.phase, ok.phase, ok.countdown_ticks),
        (StabilityPhase::Buffering, StabilityPhase::Stable, None)
    );

    let o = far_origin();
    let mut w = World::default();
    w.boxed(o, 3, 3, 3);
    w.put(pos(o.x + 1, o.y + 3, o.z + 2), AIR);
    let seed = pos(o.x + 1, o.y + 1, o.z + 1);
    let verdict = check(&w, classify, seed, Limits::default());
    let report = inspect_cleanroom(&verdict, &CleanroomParams::default());
    assert_eq!(report.status, CleanroomStatus::Failed);

    let snapshot = CleanroomDiagSnapshot::from_report(&report, Some(destab));
    let wire = encode_diag_snapshot(&snapshot).expect("编码诊断快照");
    assert_eq!(decode_diag_snapshot(&wire).expect("解码诊断快照"), snapshot);
}

#[test]
fn diag_codec_rejects_limits_unsorted_pollution_bad_enums_and_bad_utf8() {
    let o = far_origin();
    let mut w = World::default();
    w.boxed(o, 2, 2, 2);
    let verdict = check(&w, classify, o, Limits::default());
    let params = CleanroomParams {
        current_cleanliness_pct: 90,
        target_cleanliness_pct: 95,
        pollution_sources: vec![PollutionSource {
            pos: o,
            kind: PollutionKind::ExhaustLeak,
            penalty_pct: 5,
            note: "ok",
        }],
        ..CleanroomParams::default()
    };
    let report = inspect_cleanroom(&verdict, &params);
    let door = Disturbance {
        door_open: true,
        ..Disturbance::default()
    };
    let stab = StabilityState::new(90).snapshot(door, &StabilityConfig::default());
    let base = CleanroomDiagSnapshot::from_report(&report, Some(stab));
    let mut bad_milli = base.clone();
    bad_milli.stability.as_mut().unwrap().cleanliness_milli = MAX_CLEANLINESS_MILLI + 1;
    let err = Err(DiagCodecError::ValueOutOfRange {
        field: "stability.cleanliness_milli",
        value: u64::from(MAX_CLEANLINESS_MILLI + 1),
    });
    assert_eq!(encode_diag_snapshot(&bad_milli), err);
    let mut dup_pollution = base.clone();
    let first = dup_pollution.pollution_sources[0].clone();
    dup_pollution.pollution_sources.push(first);
    let err = Err(DiagCodecError::UnsortedOrDuplicate("pollution_sources"));
    assert_eq!(encode_diag_snapshot(&dup_pollution), err);

    let mut long_text = base.clone();
    long_text.hints[0].summary = "a".repeat(DIAG_MAX_TEXT_BYTES + 1);
    assert_eq!(
        encode_diag_snapshot(&long_text),
        Err(DiagCodecError::InvalidText)
    );

    let mut too_many = base.clone();
    too_many.leak_coords = (0..=DIAG_MAX_COORDS)
        .map(|i| pos(o.x + i as Coord, o.y, o.z))
        .collect();
    assert_eq!(
        encode_diag_snapshot(&too_many),
        Err(DiagCodecError::CountLimitExceeded {
            field: "leak_coords",
            count: DIAG_MAX_COORDS + 1,
            max: DIAG_MAX_COORDS,
        })
    );

    let oversized = vec![0_u8; DIAG_CODEC_MAX_BYTES + 1];
    assert_eq!(
        decode_diag_snapshot(&oversized),
        Err(DiagCodecError::PayloadTooLarge(DIAG_CODEC_MAX_BYTES + 1))
    );

    let encoded = encode_diag_snapshot(&base).expect("编码基准快照");
    let mut bad_status = encoded.clone();
    bad_status[6] = 7;
    re_sign(&mut bad_status);
    assert_eq!(
        decode_diag_snapshot(&bad_status),
        Err(DiagCodecError::InvalidEnum {
            field: "status",
            value: 7
        })
    );

    let mut bad_utf8 = encoded;
    let at = bad_utf8
        .windows(2)
        .position(|w| w == b"ok")
        .expect("定位文本字节");
    bad_utf8[at] = 0xff;
    re_sign(&mut bad_utf8);
    assert_eq!(
        decode_diag_snapshot(&bad_utf8),
        Err(DiagCodecError::InvalidText)
    );
}
