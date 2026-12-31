//! 供电模组层发电/储能/负载联动、迟滞与过载保护、步长确定性、编解码校验及 64 位坐标集成测试。

use mw_mod_power::{
    AnchorError, AnchorState, BlockPowerModule, ChunkAnchors, PowerModule, PowerReading,
    PowerSnapshot, Strategy, BLOCK_POWER_ID, LOCAL_OWNER_ID, MANIFEST, POWER_ID,
};
use mw_power::bottleneck::{BottleneckBoard, BottleneckEntry, BottleneckKind as BK};
use mw_power::hysteresis::{HysteresisController, HysteresisError, HysteresisTransition as HT};
use mw_power::hysteresis_codec::{
    checksum_fnv1a64, decode_hysteresis, decode_overview, encode_hysteresis, encode_overview,
    CodecError as CE, HysteresisRecord, PowerOverviewSnapshot, SNAPSHOT_VERSION,
};
use mw_power::overload::{inspect_line, inspect_transformer, LoadLevel as LL, LoadThresholds};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};
use mw_world::{from_i64, BlockPos, Coord, LoadTickets, HORIZONTAL_LIMIT};

fn build_world(tick_ms: u32, strategy: Strategy) -> World {
    let mut m = ModuleSet::new();
    m.add(PowerModule::new(strategy)).add(BlockPowerModule);
    m.build(WorldConfig {
        seed: 91,
        tick_ms,
        threads: 1,
    })
    .unwrap()
}

fn send_raw(w: &mut World, t: &str, op: u64, rev: u64, p: &[u8]) -> Result<u64, String> {
    w.submit(RawCmd {
        player: 1,
        op,
        target: t.into(),
        expected_revision: rev,
        payload: p.into(),
    })
    .map(|r| r.revision)
    .map_err(|e| format!("{e:?}"))
}

fn send_p(w: &mut World, op: &mut u64, rev: &mut u64, body: &str) {
    *op += 1;
    *rev = send_raw(w, POWER_ID, *op, *rev, body.as_bytes()).unwrap();
}

fn send_b(w: &mut World, op: &mut u64, body: &str) -> Vec<u8> {
    *op += 1;
    let rev = w.snapshot::<PowerReading>().unwrap().0;
    let payload = body.as_bytes().to_vec();
    w.submit(RawCmd {
        player: 1,
        op: *op,
        target: BLOCK_POWER_ID.into(),
        expected_revision: rev,
        payload,
    })
    .unwrap()
    .output
}

fn psnap(w: &World) -> PowerSnapshot {
    *w.snapshot_of::<PowerSnapshot>(POWER_ID).unwrap().1
}

fn ent(id: u64, kind: BK, pos: [Coord; 3], d: u16, ms: u64) -> BottleneckEntry {
    BottleneckEntry {
        device_id: id,
        kind,
        pos,
        detail_code: d,
        since_ms: ms,
    }
}

#[test]
fn module_manifest_and_power_command_rejects_invalid_payloads() {
    assert_eq!(MANIFEST.id, "power");
    assert_eq!(MANIFEST.namespaces, &["power"]);
    assert_eq!(MANIFEST.domains, &[POWER_ID, BLOCK_POWER_ID]);
    let mut w = build_world(50, Strategy::Flow);
    let (mut op, mut rev) = (0u64, w.revision(POWER_ID).unwrap());
    for bad in [
        b"\xff\xfe".as_slice(),
        b"",
        b"supply 0",
        b"supply 0 31",
        b"demand 200 10",
        b"unknown 0 5",
    ] {
        op += 1;
        assert!(send_raw(&mut w, POWER_ID, op, rev, bad).is_err());
    }
    assert_eq!(w.revision(POWER_ID).unwrap(), rev);
    send_p(&mut w, &mut op, &mut rev, "supply 0 20");
    send_p(&mut w, &mut op, &mut rev, "demand 0 12");
    w.advance(2_000).unwrap();
    let s = psnap(&w);
    assert_eq!(
        (s.available, s.requested, s.granted, s.delivered),
        (20, 12, 12, 24_000)
    );
}

#[test]
fn block_power_generation_storage_and_hysteresis_dispatch() {
    let mut w = build_world(50, Strategy::Flow);
    let mut op = 0u64;
    for cmd in [
        "place 0 0 0 base:solar_panel_t1",
        "place 1 0 0 base:cable",
        "place 2 0 0 base:battery",
        "place 3 0 0 base:generator",
        "fuel 3 0 0 base:coal 1",
    ] {
        send_b(&mut w, &mut op, cmd);
    }
    let mut c = HysteresisController::from_permille(250, 750).unwrap();
    let seq = [
        (500, HT::Unchanged, false),
        (250, HT::TurnedOn, true),
        (600, HT::Unchanged, true),
        (750, HT::TurnedOff, false),
        (300, HT::Unchanged, false),
    ];
    for (reading, want_edge, want_on) in seq {
        assert_eq!(c.update(reading), want_edge);
        assert_eq!(c.is_running(), want_on);
    }
    assert_eq!(
        HysteresisController::new(800, 200, false),
        Err(HysteresisError::LowAboveHigh)
    );
    w.advance(30_000).unwrap();
    let stored = w.snapshot::<PowerReading>().unwrap().1.energy[&BlockPos::new(2, 0, 0)];
    assert!(stored > 0);
    let ret = send_b(&mut w, &mut op, "remove 2 0 0");
    assert_eq!(u64::from_le_bytes(ret.try_into().unwrap()), stored);
}

#[test]
fn overload_alerts_and_bottleneck_board_waypoint_coords() {
    let th = LoadThresholds::default();
    let cases = [
        (inspect_line(1, 1, 79, 100, th), LL::Normal, false, 21),
        (inspect_line(1, 1, 80, 100, th), LL::Warn, true, 20),
        (inspect_transformer(2, 95, 100, th), LL::High, true, 5),
        (inspect_line(1, 1, 105, 100, th), LL::Overload, true, 0),
        (inspect_line(3, 2, 10, 100, th), LL::Overvoltage, true, 90),
    ];
    for (s, lv, al, rm) in cases {
        assert_eq!((s.level, s.needs_alert(), s.headroom), (lv, al, rm));
    }
    let (fx, fz): (Coord, Coord) = ((1_i64 << 40) + 17, -(1_i64 << 38) - 9);
    let mut b = BottleneckBoard::from_entries([
        ent(4, BK::Starved, [fx, 12, fz], 1, 500),
        ent(2, BK::OutputFull, [0, 4, 0], 2, 400),
        ent(3, BK::ByproductBlocked, [10, 2, -5], 3, 300),
        ent(1, BK::Undervoltage, [fx, 8, fz], 4, 200),
        ent(1, BK::Undervoltage, [fx, 8, fz], 5, 800),
    ]);
    assert_eq!(b.counts().total(), 4);
    let f = &b.entries()[0];
    assert_eq!(
        (f.kind, f.since_ms, f.detail_code),
        (BK::Undervoltage, 200, 5)
    );
    assert_eq!(f.waypoint().pos, [fx, 8, fz]);
    assert!(b.clear(1, BK::Undervoltage) && b.counts().total() == 3);
}

#[test]
fn power_modules_step_size_independent_determinism() {
    let run = |tick_ms: u32, splits: &[u64]| {
        let mut w = build_world(tick_ms, Strategy::Flow);
        let (mut op, mut rev) = (0u64, w.revision(POWER_ID).unwrap());
        send_p(&mut w, &mut op, &mut rev, "supply 0 25");
        send_p(&mut w, &mut op, &mut rev, "demand 0 18");
        send_b(&mut w, &mut op, "place 0 0 0 base:solar_panel_t1");
        send_b(&mut w, &mut op, "place 1 0 0 base:wire");
        send_b(&mut w, &mut op, "place 2 0 0 base:battery");
        for &dt in splits {
            w.advance(dt).unwrap();
        }
        (
            psnap(&w),
            w.snapshot::<PowerReading>().unwrap().1.clone(),
            w.digest(),
        )
    };
    let base = run(50, &[10_000, 15_000, 5_000]);
    assert_eq!(run(50, &[3_000, 7_000, 20_000]), base);
    for (ms, dt) in [(20, [30_000].as_slice()), (100, &[3_000, 7_000, 20_000])] {
        let (p, r, _) = run(ms, dt);
        assert_eq!((&p, &r), (&base.0, &base.1));
    }
}

#[test]
fn power_and_overview_codec_roundtrip_and_corruption_rejection() {
    let ctrl = HysteresisController::new(200, 800, true).unwrap();
    let rec = encode_hysteresis(&ctrl);
    assert_eq!(decode_hysteresis(&rec).unwrap(), ctrl);
    assert_eq!(decode_hysteresis(&rec[..rec.len() - 1]), Err(CE::Truncated));
    let mut extra = rec.to_vec();
    extra.push(0);
    assert_eq!(decode_hysteresis(&extra), Err(CE::TrailingBytes));
    let mut bad_bool = rec;
    bad_bool[16] = 2;
    assert_eq!(decode_hysteresis(&bad_bool), Err(CE::InvalidBool(2)));

    let far: Coord = (1_i64 << 42) + 33;
    let snap = PowerOverviewSnapshot {
        controllers: vec![HysteresisRecord {
            device_id: 7,
            controller: ctrl,
        }],
        bottlenecks: BottleneckBoard::from_entries([ent(
            9,
            BK::Undervoltage,
            [far, -3, -far],
            1,
            1_234,
        )]),
    };
    let enc = encode_overview(&snap).unwrap();
    assert_eq!(decode_overview(&enc).unwrap(), snap);
    assert_eq!(decode_overview(&enc[..10]), Err(CE::Truncated));
    let bad_v = SNAPSHOT_VERSION + 1;
    let cases = [
        (0, 0xff, CE::BadMagic),
        (4, SNAPSHOT_VERSION ^ bad_v, CE::UnsupportedVersion(bad_v)),
        (enc.len() - 1, 1, CE::ChecksumMismatch),
    ];
    for (idx, xor, err) in cases {
        let mut buf = enc.clone();
        buf[idx] ^= xor;
        assert_eq!(decode_overview(&buf), Err(err));
    }
    let seal = |mut b: Vec<u8>| {
        let n = b.len() - 8;
        let sum = checksum_fnv1a64(&b[..n]).to_le_bytes();
        b[n..].copy_from_slice(&sum);
        b
    };
    let mut trailing = enc.clone();
    trailing.insert(trailing.len() - 8, 0);
    assert_eq!(decode_overview(&seal(trailing)), Err(CE::TrailingBytes));
    let mut bad_kind = enc;
    bad_kind[13 + (8 + 17) + 8] = 99;
    assert_eq!(decode_overview(&seal(bad_kind)), Err(CE::InvalidKind(99)));
}

#[test]
fn block_power_and_anchor_preserve_64bit_coords_and_reject_oob() {
    let edge = from_i64(HORIZONTAL_LIMIT).unwrap();
    let (s, c, b) = (
        BlockPos::new(edge, 4, -edge),
        BlockPos::new(edge - 1, 4, -edge),
        BlockPos::new(edge - 2, 4, -edge),
    );
    let mut w = build_world(50, Strategy::Opt);
    let mut op = 0u64;
    for (p, k) in [
        (s, "base:solar_panel_t1"),
        (c, "base:cable"),
        (b, "base:battery"),
    ] {
        send_b(
            &mut w,
            &mut op,
            &format!("place {} {} {} {k}", p.x, p.y, p.z),
        );
    }
    let (before, rev) = (w.digest(), w.snapshot::<PowerReading>().unwrap().0);
    let oob = format!("place {} 0 0 base:battery", edge.saturating_add(1));
    assert!(send_raw(&mut w, BLOCK_POWER_ID, op + 1, rev, oob.as_bytes()).is_err());
    assert_eq!(w.digest(), before);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut loaded = build_world(50, Strategy::Opt);
    loaded.load(&mut store).unwrap();
    assert_eq!(loaded.digest(), before);
    let blk = &loaded.snapshot::<PowerReading>().unwrap().1.blocks;
    assert_eq!(blk.get(&s).map(String::as_str), Some("base:solar_panel_t1"));
    assert_eq!(blk.get(&b).map(String::as_str), Some("base:battery"));
    let (mut tk, mut anc) = (LoadTickets::default(), ChunkAnchors::new());
    let a = anc
        .place("overworld", s, LOCAL_OWNER_ID, 0, true, &mut tk)
        .unwrap();
    assert_eq!(a.state, AnchorState::Powered);
    let bad = anc.place(
        "overworld",
        BlockPos::new(Coord::MIN, 0, 0),
        LOCAL_OWNER_ID,
        0,
        true,
        &mut tk,
    );
    assert!(matches!(bad, Err(AnchorError::OutOfBounds(_))));
}
