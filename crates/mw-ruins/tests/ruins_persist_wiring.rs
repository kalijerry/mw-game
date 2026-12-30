//! 遗迹持久化编解码与地表结构校验器的联合契约测试：
//! 覆盖试炼阶段全变体往返、跨类型魔数混淆拒收、逐字节截断与尾随字节拒收、
//! 条目与字符串上限守卫、64 位大坐标与负坐标确定性，以及 `surface_sites_validate` 边界。

use mw_ruins::surface_sites_validate::{
    audit_surface_region, bboxes_overlap, check_anchor_spacing, horizontal_bbox_gap,
    validate_surface_site_spec, verify_anchor_admission, AdmissionRejection, SpecIssue,
};
use mw_ruins::{
    decode_ruins_snapshot, encode_ruins_snapshot, surface_site_bbox, surface_site_spec,
    ArchaeologySiteState, CampTheme, PersistCodecError, RuinsPersistSnapshot, SpawnerConfig,
    SpawnerState, SurfaceSiteAnchor, SurfaceStructureKind, SuspiciousMaterial, TrialKeyKind,
    TrialPhase, TrialSpawnerConfig, TrialSpawnerState, TrialTier, VaultKind, VaultLedger,
    MAX_PERSIST_ENTRIES, MAX_PERSIST_STRING_BYTES, RUINS_PERSIST_MAGIC, RUINS_PERSIST_VERSION,
};
use mw_world::{BlockPos, Coord};
use mw_worldgen::climate::{Biome, ClimateSource};
use mw_worldgen::terrain::{HeightSource, SEA_LEVEL};

const FAR_POS: Coord = 1_i64 << 42;
const FAR_NEG: Coord = -(1_i64 << 42);

struct ConstTerrain(Coord);
impl HeightSource for ConstTerrain {
    fn surface(&self, _seed: i64, _x: Coord, _z: Coord) -> Coord {
        self.0
    }
}

struct ConstClimate(Biome);
impl ClimateSource for ConstClimate {
    fn tiers(&self, _seed: i64, _x: Coord, _z: Coord) -> (usize, usize) {
        (0, 0)
    }
    fn node_spacing(&self) -> Coord {
        256
    }
    fn biome(&self, _seed: i64, _x: Coord, _z: Coord) -> Biome {
        self.0
    }
}

fn anchor(kind: SurfaceStructureKind, x: Coord, y: Coord, z: Coord) -> SurfaceSiteAnchor {
    let spec = surface_site_spec(kind);
    SurfaceSiteAnchor {
        kind,
        x,
        y,
        z,
        size: spec.size,
        depth_below_ground: spec.depth_below_ground,
        rotation: 0,
        site_key: 0x0102_0304_0506_0708,
        camp_theme: None,
        loot_tables: spec.loot_tables,
    }
}

fn rich_snapshot() -> RuinsPersistSnapshot {
    let cfg = TrialSpawnerConfig::default();
    let waiting = TrialSpawnerState::new(BlockPos::new(FAR_NEG, -64, FAR_NEG), cfg.clone());
    let mut active = TrialSpawnerState::new(BlockPos::new(-1, 0, 1), cfg.clone());
    assert!(active.activate(&[101, 202, 303], TrialTier::Standard));
    let mut rewarding = TrialSpawnerState::new(BlockPos::new(FAR_POS, 32, FAR_NEG), cfg.clone());
    rewarding.tier = TrialTier::Ominous;
    rewarding.participants.insert(9);
    rewarding.phase = TrialPhase::Rewarding {
        keys_to_eject: 3,
        key_kind: TrialKeyKind::OminousTrialKey,
    };
    let mut cooldown = TrialSpawnerState::new(BlockPos::new(Coord::MIN, Coord::MAX, 0), cfg);
    cooldown.phase = TrialPhase::Cooldown {
        remaining_ticks: 36_000,
    };
    let mut sp_a = SpawnerState::new(
        BlockPos::new(FAR_POS, -16, FAR_POS),
        SpawnerConfig::new("cave_crawler"),
        -77,
    );
    sp_a.config.silk_touch_harvestable = true;
    let sp_b = SpawnerState::new(
        BlockPos::new(FAR_POS, -16, FAR_POS),
        SpawnerConfig::new("stone_sentinel"),
        12,
    );
    let v_std = VaultLedger::from_claimed_ids(
        BlockPos::new(FAR_NEG, 10, FAR_POS),
        VaultKind::Standard,
        vec![8, 2, 5],
    );
    let v_om = VaultLedger::from_claimed_ids(
        BlockPos::new(Coord::MAX, -20, Coord::MIN),
        VaultKind::Ominous,
        vec![99, 100],
    );
    let mut site = ArchaeologySiteState::new(
        BlockPos::new(FAR_NEG, 5, -900),
        SuspiciousMaterial::SuspiciousGravel,
        -12345,
    );
    let _ = site.brush_tick(17);
    RuinsPersistSnapshot {
        spawners: vec![sp_a, sp_b],
        trial_spawners: vec![waiting, active, rewarding, cooldown],
        vault_ledgers: vec![v_std, v_om],
        archaeology_sites: vec![site],
    }
}

#[test]
fn roundtrips_all_trial_phases_order_independent_with_large_coords() {
    let mut a = rich_snapshot();
    let mut b = rich_snapshot();
    b.spawners.reverse();
    b.trial_spawners.reverse();
    b.vault_ledgers.reverse();
    let bytes_a = encode_ruins_snapshot(&a).expect("encode a");
    let bytes_b = encode_ruins_snapshot(&b).expect("encode b");
    assert_eq!(bytes_a, bytes_b);
    let decoded = decode_ruins_snapshot(&bytes_a).expect("decode snapshot");
    a.spawners.sort_by(|x, y| {
        (x.pos, &x.config.entity_kind, x.seed, x.spawn_index).cmp(&(
            y.pos,
            &y.config.entity_kind,
            y.seed,
            y.spawn_index,
        ))
    });
    a.trial_spawners.sort_by_key(|t| t.pos);
    a.vault_ledgers.sort_by_key(|v| v.pos);
    a.archaeology_sites.sort_by_key(|s| s.pos);
    assert_eq!(decoded, a);
    assert_eq!(decoded.trial_spawners[0].pos.x, Coord::MIN);
    assert_eq!(decoded.vault_ledgers[1].pos.x, Coord::MAX);
}

#[test]
fn rejects_cross_type_magics_and_version_boundaries() {
    let base = encode_ruins_snapshot(&RuinsPersistSnapshot::default()).expect("encode empty");
    for magic in [*b"MWRA", *b"MWPL", *b"MWRV", *b"MWTS", *b"PRWM", [0; 4]] {
        let mut buf = base.clone();
        buf[..4].copy_from_slice(&magic);
        assert_eq!(
            decode_ruins_snapshot(&buf),
            Err(PersistCodecError::InvalidMagic)
        );
    }
    for version in [0_u16, RUINS_PERSIST_VERSION.wrapping_add(1), u16::MAX] {
        let mut buf = base.clone();
        buf[4..6].copy_from_slice(&version.to_le_bytes());
        assert_eq!(
            decode_ruins_snapshot(&buf),
            Err(PersistCodecError::UnsupportedVersion {
                found: version,
                expected: RUINS_PERSIST_VERSION,
            })
        );
    }
}

#[test]
fn rejects_every_prefix_truncation_trailing_bytes_and_limits() {
    let bytes = encode_ruins_snapshot(&rich_snapshot()).expect("encode rich");
    for len in 0..bytes.len() {
        let res = decode_ruins_snapshot(&bytes[..len]);
        assert!(matches!(res, Err(PersistCodecError::Truncated { .. })));
    }
    for extra in [1_usize, 4, 16] {
        let mut buf = bytes.clone();
        buf.resize(buf.len() + extra, 0x5A);
        let err = decode_ruins_snapshot(&buf).unwrap_err();
        assert_eq!(err, PersistCodecError::TrailingBytes { count: extra });
    }
    let mut header = RUINS_PERSIST_MAGIC.to_vec();
    header.extend_from_slice(&RUINS_PERSIST_VERSION.to_le_bytes());
    let mut too_many = header.clone();
    too_many.extend_from_slice(&(MAX_PERSIST_ENTRIES + 1).to_le_bytes());
    assert!(matches!(
        decode_ruins_snapshot(&too_many),
        Err(PersistCodecError::CountLimitExceeded {
            field: "spawners",
            ..
        })
    ));
    let mut long_str = header;
    long_str.extend_from_slice(&1_u32.to_le_bytes());
    long_str.extend_from_slice(&[0_u8; 24]);
    long_str.extend_from_slice(&(MAX_PERSIST_STRING_BYTES + 1).to_le_bytes());
    assert!(matches!(
        decode_ruins_snapshot(&long_str),
        Err(PersistCodecError::CountLimitExceeded {
            field: "spawner.entity_kind",
            ..
        })
    ));
}

#[test]
fn rejects_invalid_trial_and_archaeology_invariants_on_encode() {
    let mut s = RuinsPersistSnapshot::default();
    let mut t = TrialSpawnerState::new(BlockPos::new(0, 0, 0), TrialSpawnerConfig::default());
    t.config.activation_radius = -1;
    s.trial_spawners.push(t.clone());
    assert!(matches!(
        encode_ruins_snapshot(&s),
        Err(PersistCodecError::InvalidValue {
            field: "trial.activation_radius"
        })
    ));
    s.trial_spawners[0].config.activation_radius = 16;
    s.trial_spawners[0].phase = TrialPhase::Active {
        current_wave: 0,
        total_waves: 2,
        remaining_in_wave: 3,
    };
    assert!(matches!(
        encode_ruins_snapshot(&s),
        Err(PersistCodecError::InvalidValue {
            field: "trial.phase.wave"
        })
    ));
    s.trial_spawners.clear();
    let mut site = ArchaeologySiteState::new(
        BlockPos::new(0, 0, 0),
        SuspiciousMaterial::SuspiciousSand,
        1,
    );
    site.required_ticks = 0;
    site.progress_ticks = 0;
    s.archaeology_sites.push(site);
    assert!(matches!(
        encode_ruins_snapshot(&s),
        Err(PersistCodecError::InvalidValue {
            field: "archaeology.required_ticks"
        })
    ));
}

#[test]
fn surface_sites_validate_boundaries_at_64bit_extremes() {
    let mut spec = surface_site_spec(SurfaceStructureKind::DesertWell);
    spec.cell = 0;
    spec.margin = i64::MAX / 2 + 1;
    spec.loot_tables = &[];
    let issues = validate_surface_site_spec(&spec);
    assert!(issues.contains(&SpecIssue::NonPositiveCell(spec.kind)));
    assert!(issues.contains(&SpecIssue::NonPositiveInnerSpan(spec.kind)));
    assert!(issues.contains(&SpecIssue::EmptyLootTables(spec.kind)));
    spec.loot_tables = &["surface:"];
    let p_issues = validate_surface_site_spec(&spec);
    assert!(p_issues.contains(&SpecIssue::InvalidLootTablePrefix(spec.kind)));

    let land = ConstTerrain(SEA_LEVEL + 4);
    let desert = ConstClimate(Biome::RedSand);
    let mut bad = anchor(SurfaceStructureKind::DesertWell, 0, SEA_LEVEL + 4, 0);
    bad.size = [1, 1, 1];
    assert_eq!(
        verify_anchor_admission(&bad, &land, &desert, 7),
        Err(AdmissionRejection::SizeMismatch)
    );
    let mut bad = anchor(SurfaceStructureKind::DesertWell, 0, SEA_LEVEL + 4, 0);
    bad.depth_below_ground = 99;
    assert_eq!(
        verify_anchor_admission(&bad, &land, &desert, 7),
        Err(AdmissionRejection::DepthMismatch)
    );
    let mut bad = anchor(SurfaceStructureKind::DesertWell, 0, SEA_LEVEL + 4, 0);
    bad.camp_theme = Some(CampTheme::Steppe);
    assert!(matches!(
        verify_anchor_admission(&bad, &land, &desert, 7),
        Err(AdmissionRejection::CampThemeMismatch { expected: None, .. })
    ));

    let kind = SurfaceStructureKind::DesertWell;
    let left = anchor(kind, Coord::MIN + 16, SEA_LEVEL, 0);
    let right = anchor(kind, Coord::MAX - 16, SEA_LEVEL, 0);
    assert!(!bboxes_overlap(
        surface_site_bbox(&left),
        surface_site_bbox(&right)
    ));
    assert_eq!(horizontal_bbox_gap(&left, &right), Coord::MAX);
    let (ta, tb) = (anchor(kind, 0, SEA_LEVEL, 0), anchor(kind, 5, SEA_LEVEL, 0));
    assert!(check_anchor_spacing(&[ta, tb], 0).is_empty());
    assert_eq!(check_anchor_spacing(&[ta, tb], 1).len(), 1);
    let (lo, hi) = ([FAR_NEG, FAR_NEG], [FAR_NEG + 2048, FAR_NEG + 2048]);
    let r1 = audit_surface_region(99, &land, &desert, lo, hi, 0);
    assert_eq!(r1, audit_surface_region(99, &land, &desert, lo, hi, 0));
    assert!(r1.rejected_anchors.is_empty());
}
