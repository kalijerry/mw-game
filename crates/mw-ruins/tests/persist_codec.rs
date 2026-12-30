use mw_ruins::{
    decode_ruins_snapshot, encode_ruins_snapshot, ArchaeologySiteState, BreakCause,
    PersistCodecError, RuinsPersistSnapshot, SiteStatus, SpawnerConfig, SpawnerState,
    SuspiciousMaterial, TrialKeyKind, TrialPhase, TrialSpawnerConfig, TrialSpawnerState, TrialTier,
    VaultKind, VaultLedger, VaultOpenError, RUINS_PERSIST_MAGIC, RUINS_PERSIST_VERSION,
};
use mw_world::{BlockPos, Coord};

fn sample_snapshot() -> RuinsPersistSnapshot {
    let mut spawner = SpawnerState::new(
        BlockPos::new(Coord::MIN, -12, 48),
        SpawnerConfig::new("cave_crawler"),
        99_123,
    );
    spawner.delay_ticks = 320;
    spawner.spawn_index = 7;

    let mut trial = TrialSpawnerState::new(
        BlockPos::new(1024, 24, Coord::MAX),
        TrialSpawnerConfig::default(),
    );
    assert!(trial.activate(&[42, 7], TrialTier::Ominous));
    let _ = trial.record_defeat(1);

    let mut vault = VaultLedger::new(BlockPos::new(-300, 16, 64), VaultKind::Ominous);
    assert!(vault.try_open(7, TrialKeyKind::OminousTrialKey).is_ok());
    assert!(vault.try_open(42, TrialKeyKind::OminousTrialKey).is_ok());

    let mut site_brushing = ArchaeologySiteState::new(
        BlockPos::new(12, -4, 88),
        SuspiciousMaterial::SuspiciousSand,
        5,
    );
    let _ = site_brushing.brush_tick(48);

    let mut site_shattered = ArchaeologySiteState::new(
        BlockPos::new(13, -4, 88),
        SuspiciousMaterial::SuspiciousGravel,
        6,
    );
    let _ = site_shattered.break_or_drop(BreakCause::FallImpact);

    let mut site_unearthed = ArchaeologySiteState::new(
        BlockPos::new(14, -4, 88),
        SuspiciousMaterial::SuspiciousSand,
        7,
    );
    let _ = site_unearthed.brush_tick(site_unearthed.required_ticks);

    RuinsPersistSnapshot {
        spawners: vec![spawner],
        trial_spawners: vec![trial],
        vault_ledgers: vec![vault],
        archaeology_sites: vec![site_brushing, site_shattered, site_unearthed],
    }
}

#[test]
fn empty_snapshot_roundtrips() {
    let snapshot = RuinsPersistSnapshot::default();
    let bytes = encode_ruins_snapshot(&snapshot).expect("encode empty snapshot");
    assert_eq!(&bytes[..4], &RUINS_PERSIST_MAGIC);
    assert_eq!(
        u16::from_le_bytes([bytes[4], bytes[5]]),
        RUINS_PERSIST_VERSION
    );
    let decoded = decode_ruins_snapshot(&bytes).expect("decode empty snapshot");
    assert_eq!(decoded, snapshot);
}

#[test]
fn full_snapshot_roundtrips_with_extreme_coords() {
    let snapshot = sample_snapshot();
    let bytes = encode_ruins_snapshot(&snapshot).expect("encode snapshot");
    let decoded = decode_ruins_snapshot(&bytes).expect("decode snapshot");
    assert_eq!(decoded, snapshot);

    // 断线重连后试炼波次、宝库已领账本与考古状态保持一致。
    let mut vault = decoded.vault_ledgers[0].clone();
    assert_eq!(
        vault.try_open(7, TrialKeyKind::OminousTrialKey),
        Err(VaultOpenError::AlreadyClaimed { player_id: 7 })
    );
    assert_eq!(decoded.archaeology_sites[0].progress_ticks, 48);
    assert_eq!(decoded.archaeology_sites[1].status, SiteStatus::Shattered);
    assert_eq!(decoded.archaeology_sites[2].status, SiteStatus::Unearthed);
    assert!(matches!(
        decoded.trial_spawners[0].phase,
        TrialPhase::Active {
            current_wave: 1,
            ..
        }
    ));
}

#[test]
fn encoding_is_order_independent() {
    let mut a = sample_snapshot();
    let mut b = sample_snapshot();
    a.spawners.push(SpawnerState::new(
        BlockPos::new(50, 10, -50),
        SpawnerConfig::new("bone_archer"),
        11,
    ));
    b.spawners = a.spawners.iter().rev().cloned().collect();

    a.vault_ledgers.push(VaultLedger::new(
        BlockPos::new(9, 9, 9),
        VaultKind::Standard,
    ));
    b.vault_ledgers = a.vault_ledgers.iter().rev().cloned().collect();

    a.archaeology_sites.reverse();

    let bytes_a = encode_ruins_snapshot(&a).expect("encode a");
    let bytes_b = encode_ruins_snapshot(&b).expect("encode b");
    assert_eq!(bytes_a, bytes_b);
}

#[test]
fn rejects_bad_magic_and_unsupported_version() {
    let mut bytes = encode_ruins_snapshot(&RuinsPersistSnapshot::default()).expect("encode");
    bytes[0] = b'X';
    assert_eq!(
        decode_ruins_snapshot(&bytes),
        Err(PersistCodecError::InvalidMagic)
    );

    let mut bad_ver = encode_ruins_snapshot(&RuinsPersistSnapshot::default()).expect("encode");
    let next_ver = RUINS_PERSIST_VERSION.wrapping_add(1).to_le_bytes();
    bad_ver[4] = next_ver[0];
    bad_ver[5] = next_ver[1];
    assert_eq!(
        decode_ruins_snapshot(&bad_ver),
        Err(PersistCodecError::UnsupportedVersion {
            found: RUINS_PERSIST_VERSION.wrapping_add(1),
            expected: RUINS_PERSIST_VERSION,
        })
    );
}

#[test]
fn rejects_truncated_and_trailing_bytes() {
    let bytes = encode_ruins_snapshot(&sample_snapshot()).expect("encode");
    assert!(matches!(
        decode_ruins_snapshot(&bytes[..bytes.len() - 1]),
        Err(PersistCodecError::Truncated { .. })
    ));

    let mut with_extra = bytes;
    with_extra.push(0xAA);
    assert_eq!(
        decode_ruins_snapshot(&with_extra),
        Err(PersistCodecError::TrailingBytes { count: 1 })
    );
}

#[test]
fn rejects_invalid_invariants_on_encode() {
    let mut bad_spawner = RuinsPersistSnapshot::default();
    let mut cfg = SpawnerConfig::new("dust_mite");
    cfg.min_delay_ticks = 400;
    cfg.max_delay_ticks = 100;
    bad_spawner
        .spawners
        .push(SpawnerState::new(BlockPos::new(0, 0, 0), cfg, 1));
    assert_eq!(
        encode_ruins_snapshot(&bad_spawner),
        Err(PersistCodecError::InvalidValue {
            field: "spawner.max_delay_ticks",
        })
    );

    let mut bad_site = RuinsPersistSnapshot::default();
    let mut site = ArchaeologySiteState::new(
        BlockPos::new(0, 0, 0),
        SuspiciousMaterial::SuspiciousSand,
        1,
    );
    site.progress_ticks = site.required_ticks + 1;
    bad_site.archaeology_sites.push(site);
    assert_eq!(
        encode_ruins_snapshot(&bad_site),
        Err(PersistCodecError::InvalidValue {
            field: "archaeology.progress_ticks",
        })
    );
}

#[test]
fn rejects_invalid_enum_tag_and_utf8() {
    let mut bytes = encode_ruins_snapshot(&RuinsPersistSnapshot::default()).expect("encode");
    // 将 vault_ledgers 数量改为 1 并写入非法 kind tag=9。
    let vault_count_offset = 4 + 2 + 4 + 4;
    bytes[vault_count_offset..vault_count_offset + 4].copy_from_slice(&1u32.to_le_bytes());
    let mut payload = bytes[..vault_count_offset + 4].to_vec();
    payload.extend_from_slice(&0i64.to_le_bytes()); // x
    payload.extend_from_slice(&0i64.to_le_bytes()); // y
    payload.extend_from_slice(&0i64.to_le_bytes()); // z
    payload.push(9); // invalid vault kind
    payload.extend_from_slice(&0u32.to_le_bytes()); // claimed_ids count
    payload.extend_from_slice(&0u32.to_le_bytes()); // archaeology_sites count
    assert_eq!(
        decode_ruins_snapshot(&payload),
        Err(PersistCodecError::InvalidTag {
            field: "vault.kind",
            value: 9,
        })
    );

    // 构造 spawner.entity_kind 非法 UTF-8。
    let mut bad_utf8 = Vec::new();
    bad_utf8.extend_from_slice(&RUINS_PERSIST_MAGIC);
    bad_utf8.extend_from_slice(&RUINS_PERSIST_VERSION.to_le_bytes());
    bad_utf8.extend_from_slice(&1u32.to_le_bytes()); // spawner count
    bad_utf8.extend_from_slice(&0i64.to_le_bytes()); // x
    bad_utf8.extend_from_slice(&0i64.to_le_bytes()); // y
    bad_utf8.extend_from_slice(&0i64.to_le_bytes()); // z
    bad_utf8.extend_from_slice(&1u32.to_le_bytes()); // string len
    bad_utf8.push(0xFF); // invalid UTF-8 byte
    assert_eq!(
        decode_ruins_snapshot(&bad_utf8),
        Err(PersistCodecError::InvalidUtf8 {
            field: "spawner.entity_kind",
        })
    );
}
