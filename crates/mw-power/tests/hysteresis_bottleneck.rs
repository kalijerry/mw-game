use mw_power::bottleneck::{
    BottleneckBoard, BottleneckEntry, BottleneckKind as Kind, Coord, WorldPos,
};
use mw_power::hysteresis::{
    energy_permille, HysteresisController as Ctrl, HysteresisError as HErr,
    HysteresisTransition as Tr, PERMILLE_MAX,
};
use mw_power::hysteresis_codec::{
    checksum_fnv1a64, decode_hysteresis, decode_overview, encode_hysteresis, encode_overview,
    CodecError as CErr, HysteresisRecord, PowerOverviewSnapshot as Snapshot,
    HYSTERESIS_RECORD_BYTES, MAX_ENTRIES, SNAPSHOT_MAGIC, SNAPSHOT_VERSION,
};
use mw_power::overload::{
    inspect_line, inspect_transformer, load_ratio_permille, LoadLevel as Lv, LoadThresholds,
};

fn rewrite_checksum(bytes: &mut [u8]) {
    let split = bytes.len() - 8;
    let sum = checksum_fnv1a64(&bytes[..split]);
    bytes[split..].copy_from_slice(&sum.to_le_bytes());
}

fn ent(id: u64, kind: Kind, pos: WorldPos, detail_code: u16, since_ms: u64) -> BottleneckEntry {
    BottleneckEntry {
        device_id: id,
        kind,
        pos,
        detail_code,
        since_ms,
    }
}

fn rec(device_id: u64, controller: Ctrl) -> HysteresisRecord {
    HysteresisRecord {
        device_id,
        controller,
    }
}

#[test]
fn hysteresis_dual_threshold_latching_boundaries_and_validation() {
    assert_eq!(Ctrl::new(600, 200, false), Err(HErr::LowAboveHigh));
    assert_eq!(
        Ctrl::from_permille(PERMILLE_MAX + 1, PERMILLE_MAX),
        Err(HErr::OutOfRange)
    );
    assert_eq!(
        Ctrl::from_permille(100, PERMILLE_MAX + 1),
        Err(HErr::OutOfRange)
    );

    let mut ctrl = Ctrl::from_permille(250, 750).unwrap();
    assert_eq!(ctrl.low(), 250);
    assert_eq!(ctrl.high(), 750);
    assert!(!ctrl.is_running());
    assert!(ctrl.in_deadband(500) && !ctrl.in_deadband(250) && !ctrl.in_deadband(750));

    // 区间内保持初始关闭，低于或等于下限开启
    assert_eq!(ctrl.update(500), Tr::Unchanged);
    assert_eq!(ctrl.update(251), Tr::Unchanged);
    assert!(!ctrl.is_running());
    assert_eq!(ctrl.update(250), Tr::TurnedOn);
    assert!(ctrl.is_running());
    assert_eq!(ctrl.update(0), Tr::Unchanged);

    // 区间内反复波动保持开启，不抖动
    for level in [251, 400, 620, 749, 500, 260] {
        assert_eq!(ctrl.update(level), Tr::Unchanged);
        assert!(ctrl.is_running());
    }

    // 达到或高于上限关闭，回落至死区内保持关闭
    assert_eq!(ctrl.update(750), Tr::TurnedOff);
    assert!(!ctrl.is_running());
    assert_eq!(ctrl.update(999), Tr::Unchanged);
    for level in [749, 600, 350, 251] {
        assert_eq!(ctrl.update(level), Tr::Unchanged);
        assert!(!ctrl.is_running());
    }
    assert_eq!(ctrl.update(249), Tr::TurnedOn);

    // 强制旁路可在死区内切换锁存状态，后续读数继续遵循该状态
    ctrl.force(false);
    assert_eq!(ctrl.update(500), Tr::Unchanged);
    assert!(!ctrl.is_running());

    // 零容量、超额与超大储能容量均不溢出且边界明确
    assert_eq!(energy_permille(100, 0), 0);
    assert_eq!(energy_permille(500, 200), PERMILLE_MAX);
    assert_eq!(ctrl.update_level(10, 0), Tr::TurnedOn);
    let cap = u64::MAX / 2;
    assert_eq!(ctrl.update_level(cap / 2, cap), Tr::Unchanged);
    assert_eq!(ctrl.update_level(cap, cap), Tr::TurnedOff);

    // 等阈值边界优先开启
    let mut tight = Ctrl::new(500, 500, false).unwrap();
    assert_eq!(tight.update(500), Tr::TurnedOn);
    assert_eq!(tight.update(501), Tr::TurnedOff);
}

#[test]
fn overload_inspection_drives_bottleneck_priority_and_coords() {
    let th = LoadThresholds {
        warn_permille: 750,
        high_permille: 900,
    };
    let normal = inspect_line(2, 2, 74, 100, th);
    assert_eq!(normal.level, Lv::Normal);
    assert_eq!(normal.headroom, 26);
    assert!(!normal.needs_alert());

    let warn = inspect_line(2, 2, 75, 100, th);
    assert_eq!((warn.level, warn.load_permille), (Lv::Warn, 750));
    assert!(warn.needs_alert());

    let high = inspect_line(2, 2, 90, 100, th);
    assert_eq!((high.level, high.needs_alert()), (Lv::High, true));

    let ovl = inspect_line(2, 2, 130, 100, th);
    assert_eq!(
        (ovl.level, ovl.headroom, ovl.load_permille),
        (Lv::Overload, 0, 1300)
    );

    let ovv = inspect_line(4, 2, 10, 100, th);
    assert_eq!(ovv.level, Lv::Overvoltage);
    assert!(ovv.level > Lv::Overload);

    let xf = inspect_transformer(3, u64::MAX / 2, u64::MAX, th);
    assert_eq!((xf.tier, xf.rated_tier, xf.load_permille), (3, 3, 499));
    assert_eq!(
        (load_ratio_permille(0, 0), load_ratio_permille(5, 0)),
        (0, u32::MAX)
    );

    let far_pos: Coord = 10_000_000_000_000;
    let far_neg: Coord = -9_876_543_210_987;
    let line_kind = if ovv.needs_alert() {
        Kind::Undervoltage
    } else {
        Kind::Starved
    };
    let mut board = BottleneckBoard::new();
    board.report(ent(50, Kind::Starved, [far_pos, 64, far_neg], 1, 100));
    board.report(ent(40, Kind::OutputFull, [Coord::MAX, 12, -5], 2, 100));
    board.report(ent(
        30,
        Kind::ByproductBlocked,
        [Coord::MIN, 0, far_pos],
        3,
        100,
    ));
    board.report(ent(20, line_kind, [far_neg, -64, far_pos], 4, 500));

    let ordered: Vec<Kind> = board.entries().iter().map(|e| e.kind).collect();
    assert_eq!(
        ordered,
        vec![
            Kind::Undervoltage,
            Kind::ByproductBlocked,
            Kind::OutputFull,
            Kind::Starved
        ]
    );
    assert_eq!(board.counts().total(), 4);

    // 重复上报同设备同类型时保留最早 since_ms，并更新位置与细节码
    board.report(ent(20, Kind::Undervoltage, [far_neg, -32, far_pos], 9, 999));
    let first = board.entries()[0];
    assert_eq!(
        (first.since_ms, first.pos, first.detail_code),
        (500, [far_neg, -32, far_pos], 9)
    );

    let wp = board.by_kind(Kind::ByproductBlocked)[0].waypoint();
    assert_eq!((wp.pos, wp.device_id), ([Coord::MIN, 0, far_pos], 30));
    assert_eq!(wp.label_key, "power.bottleneck.byproduct_blocked");

    assert!(board.clear(40, Kind::OutputFull));
    assert!(!board.clear(40, Kind::OutputFull));
    assert_eq!(board.clear_device(50), 1);
    assert_eq!(board.counts().total(), 2);
}

#[test]
fn overview_codec_is_order_independent_and_preserves_latch_state() {
    let mut running = Ctrl::from_permille(200, 800).unwrap();
    assert_eq!(running.update(180), Tr::TurnedOn);
    let stopped = Ctrl::from_permille(300, 900).unwrap();

    let far_x: Coord = 12_345_678_901_234;
    let far_z: Coord = -54_321_098_765_432;
    let rows = [
        ent(9, Kind::Starved, [far_x, 64, far_z], 4, 200),
        ent(8, Kind::Starved, [far_x, 64, far_z], 2, 200),
        ent(7, Kind::OutputFull, [-far_x, 12, 0], 1, 150),
        ent(6, Kind::ByproductBlocked, [0, -10, far_z], 3, 120),
        ent(5, Kind::Undervoltage, [Coord::MIN, 0, Coord::MAX], 7, 300),
    ];
    let mut rev = rows;
    rev.reverse();

    let snap_a = Snapshot {
        controllers: vec![rec(20, stopped), rec(10, running)],
        bottlenecks: BottleneckBoard::from_entries(rows),
    };
    let snap_b = Snapshot {
        controllers: vec![rec(10, running), rec(20, stopped)],
        bottlenecks: BottleneckBoard::from_entries(rev),
    };

    let bytes_a = encode_overview(&snap_a).unwrap();
    let bytes_b = encode_overview(&snap_b).unwrap();
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(
        (&bytes_a[0..4], bytes_a[4]),
        (&SNAPSHOT_MAGIC[..], SNAPSHOT_VERSION)
    );

    let decoded = decode_overview(&bytes_a).unwrap();
    assert_eq!(decoded.bottlenecks, snap_b.bottlenecks);
    assert_eq!(
        decoded.bottlenecks.entries()[0].pos,
        [Coord::MIN, 0, Coord::MAX]
    );
    assert_eq!(decoded.controllers[0].device_id, 10);

    // 解码后的控制器在死区内保持开启状态
    let mut restored = decoded.controllers[0].controller;
    assert_eq!(restored.update(500), Tr::Unchanged);
    assert!(restored.is_running());
    assert_eq!(restored.update(800), Tr::TurnedOff);
}

#[test]
fn codec_rejects_corrupted_truncated_and_invalid_payloads() {
    let ctrl = Ctrl::new(100, 900, true).unwrap();
    let raw = encode_hysteresis(&ctrl);
    assert_eq!(raw.len(), HYSTERESIS_RECORD_BYTES);
    assert_eq!(decode_hysteresis(&raw), Ok(ctrl));
    assert_eq!(decode_hysteresis(&raw[..5]), Err(CErr::Truncated));

    let mut bad_bool = raw;
    bad_bool[16] = 9;
    assert_eq!(decode_hysteresis(&bad_bool), Err(CErr::InvalidBool(9)));

    let mut inverted = raw;
    inverted[0..8].copy_from_slice(&500u64.to_le_bytes());
    inverted[8..16].copy_from_slice(&100u64.to_le_bytes());
    assert_eq!(
        decode_hysteresis(&inverted),
        Err(CErr::InvalidHysteresis(HErr::LowAboveHigh))
    );

    let snapshot = Snapshot {
        controllers: vec![rec(1, ctrl)],
        bottlenecks: BottleneckBoard::from_entries([ent(1, Kind::Undervoltage, [1, 2, 3], 0, 10)]),
    };
    let encoded = snapshot.encode().unwrap();

    let mut dup = snapshot.clone();
    dup.controllers.push(rec(1, ctrl));
    assert_eq!(dup.encode(), Err(CErr::DuplicateDeviceId(1)));

    let mut bad_magic = encoded.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(decode_overview(&bad_magic), Err(CErr::BadMagic));

    let mut bad_version = encoded.clone();
    bad_version[4] = SNAPSHOT_VERSION + 2;
    assert_eq!(
        decode_overview(&bad_version),
        Err(CErr::UnsupportedVersion(SNAPSHOT_VERSION + 2))
    );

    let mut bad_checksum = encoded.clone();
    let mid = bad_checksum.len() / 2;
    bad_checksum[mid] ^= 0x04;
    assert_eq!(decode_overview(&bad_checksum), Err(CErr::ChecksumMismatch));

    let mut trailing = encoded.clone();
    trailing.insert(trailing.len() - 8, 0x55);
    rewrite_checksum(&mut trailing);
    assert_eq!(decode_overview(&trailing), Err(CErr::TrailingBytes));

    let mut too_many = encoded.clone();
    too_many[5..9].copy_from_slice(&((MAX_ENTRIES as u32) + 1).to_le_bytes());
    rewrite_checksum(&mut too_many);
    assert_eq!(
        decode_overview(&too_many),
        Err(CErr::TooManyEntries(MAX_ENTRIES + 1))
    );

    let mut bad_kind = encoded;
    let kind_offset = 13 + (8 + HYSTERESIS_RECORD_BYTES) + 8;
    bad_kind[kind_offset] = 4;
    rewrite_checksum(&mut bad_kind);
    assert_eq!(decode_overview(&bad_kind), Err(CErr::InvalidKind(4)));
}
