//! 勘探模组层联动、元数据增量卷、路标编解码、步长确定性与 64 位坐标集成测试。

use mw_mod_survey::{
    apply_layer_delta, export_layer_delta, layer_hash, record_survey_meta, DepositInfo, FieldInfo,
    Layer, Reading, SiteKey, SiteKind, SurveyModule, SurveySnapshot, VeinMeta, MANIFEST, SURVEY_ID,
};
use mw_runtime::{Coord, MemoryStore, ModuleSet, Persist, RawCmd, World, WorldConfig};
use mw_survey::{
    OverlayFilter, OverlayLayer, RectQuery, SiteOverlayNode, SurveyOverlaySave, SurveyWorld,
    VeinStatus, VeinWaypointBook, OVERLAY_DOMAIN,
};
use std::collections::BTreeSet;
use SiteKind::{Deposit, FluidField, Ruin};

const FAR: Coord = 1_000_000_000_000;
const DEP_POS: [Coord; 3] = [128, 16, -64];
const FLD_POS: [Coord; 3] = [16, 0, -4];
const FAR_POS: [Coord; 3] = [FAR + 32, -24, -FAR - 16];

const fn sk(kind: SiteKind, pos: [Coord; 3]) -> SiteKey {
    SiteKey { kind, pos }
}

const fn rd(remaining: u32, at_ms: u64) -> Reading {
    Reading { remaining, at_ms }
}

struct TestWorld;
impl SurveyWorld for TestWorld {
    fn deposits_in(&self, _: Coord, _: Coord, _: Coord, _: Coord) -> Vec<DepositInfo> {
        vec![DepositInfo {
            key: sk(Deposit, DEP_POS),
            main: "iron".into(),
            comps: vec![("tin".into(), 12)],
            band: 2,
            remaining: 42,
            root: DEP_POS,
        }]
    }
    fn fields_in(&self, _: Coord, _: Coord, _: Coord, _: Coord) -> Vec<FieldInfo> {
        let (key, fluid, reserve_permille) = (sk(FluidField, FLD_POS), "brine".into(), 640);
        vec![FieldInfo {
            key,
            fluid,
            reserve_permille,
        }]
    }
    fn field_position(&self, _: &FieldInfo) -> [Coord; 3] {
        [256, 0, -64]
    }
}

fn build_world(with_world: bool, tick_ms: u32) -> World {
    let mut set = ModuleSet::new();
    set.add(if with_world {
        SurveyModule::with_world(TestWorld)
    } else {
        SurveyModule::default()
    });
    set.build(WorldConfig {
        seed: 42,
        tick_ms,
        threads: 1,
    })
    .unwrap()
}

fn exec_raw(w: &mut World, player: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(SURVEY_ID).unwrap();
    let cmd = RawCmd {
        target: SURVEY_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: payload.to_vec(),
    };
    let before = w.digest();
    w.submit(cmd).map(|r| r.output).map_err(|e| {
        assert_eq!(before, w.digest());
        format!("{e:?}")
    })
}

fn exec(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    exec_raw(w, player, text.as_bytes())
}

fn snap(w: &World) -> &SurveySnapshot {
    w.snapshot::<SurveySnapshot>().unwrap().1
}

#[test]
fn manifest_and_command_validation_rejects_bad_payloads() {
    assert_eq!(MANIFEST.id, "survey");
    assert_eq!(MANIFEST.namespaces, &["survey"]);
    assert_eq!(MANIFEST.domains, &[SURVEY_ID]);
    let mut w = build_world(false, 50);
    let rev = w.revision(SURVEY_ID).unwrap();
    let bad: [&[u8]; 14] = [
        b"\xff\xfe",
        b"",
        b"unknown 1 2 3",
        b"discover cave 0 0 0",
        b"discover deposit nope 0 0",
        b"scan 1 0 0 0",
        b"scan 0 0 0 0",
        b"mark 1 2 3 3",
        b"reveal 0 0 17",
        b"reveal bad 0 1",
        b"probe",
        b"probe solid solid solid solid solid solid solid solid solid",
        b"share 7",
        b"share 8",
    ];
    for p in bad {
        assert!(exec_raw(&mut w, 7, p).is_err());
    }
    assert_eq!(w.revision(SURVEY_ID).unwrap(), rev);
}

#[test]
fn mark_discover_scan_and_reset_isolation_across_players() {
    let mut w = build_world(true, 50);
    let (dk, fk) = (sk(Deposit, DEP_POS), sk(FluidField, FLD_POS));
    exec(&mut w, 1, "mark 128 16 -64 1").unwrap();
    assert_eq!(snap(&w).project(1, dk).unwrap().level, 1);
    exec(&mut w, 1, "mark 128 16 -64 2").unwrap();
    assert_eq!(snap(&w).project(1, dk).unwrap().level, 2);
    exec(&mut w, 1, "scan 3 128 16 -64").unwrap();
    let dep = snap(&w).project(1, dk).unwrap();
    assert_eq!((dep.level, dep.reading.unwrap().remaining), (3, 42));
    assert_eq!(
        snap(&w).project(1, fk).unwrap().reading.unwrap().remaining,
        640
    );
    // 低等级档案标记不会覆盖已有 3 级详勘。
    exec(&mut w, 1, "mark 128 16 -64 1").unwrap();
    assert_eq!(snap(&w).project(1, dk).unwrap().level, 3);
    exec(&mut w, 1, "discover ruin 10 20 30").unwrap();
    assert_eq!(snap(&w).count(1, Ruin), 1);
    exec(&mut w, 1, "share 2").unwrap();
    assert_eq!(snap(&w).count(2, Ruin), 1);
    exec(&mut w, 1, "reset 1").unwrap();
    assert_eq!(
        (snap(&w).count(1, Deposit), snap(&w).count(2, Deposit)),
        (0, 1)
    );
}

#[test]
fn layer_meta_delta_roundtrip_and_invalid_inputs() {
    let (dk, fk) = (sk(Deposit, FAR_POS), sk(FluidField, [FAR, 0, 8]));
    let mut layer = Layer::default();
    let (b, ok) = (VeinMeta::default(), record_survey_meta);
    let m1 = VeinMeta {
        archetype: Some(9),
        ..b
    };
    let m2 = VeinMeta {
        strike_dir: Some(8),
        ..b
    };
    let m3 = VeinMeta {
        depth_band: Some((20, 10)),
        ..b
    };
    let m4 = VeinMeta {
        grade_shell_summary: Some([10, 20, 30, 30]),
        ..b
    };
    for m in [m1, m2, m3, m4] {
        assert!(ok(&mut layer, dk, 2, Some(m), None).is_err());
    }
    let reading = rd(75, 500);
    for (k, lv, r) in [
        (dk, 0, None),
        (dk, 4, None),
        (dk, 2, Some(reading)),
        (fk, 3, Some(rd(1001, 500))),
    ] {
        assert!(ok(&mut layer, k, lv, None, r).is_err());
    }
    let meta = VeinMeta {
        archetype: Some(3),
        strike_dir: Some(5),
        depth_band: Some((-120, 48)),
        grade_shell_summary: Some([15, 25, 35, 25]),
    };
    ok(&mut layer, dk, 3, Some(meta), Some(reading)).unwrap();
    let (delta, expected) = (export_layer_delta(&layer, 600), layer_hash(&layer));
    let mut peer = Layer::default();
    assert_eq!(apply_layer_delta(&mut peer, &delta).unwrap(), expected);
    assert_eq!(apply_layer_delta(&mut peer, &delta).unwrap(), expected);
    let e = peer.get(&dk).unwrap();
    assert_eq!(
        (e.level, e.reading, e.vein_meta),
        (3, Some(reading), Some(meta))
    );
    let mut bad = delta.clone();
    let mid = bad.len() / 2;
    bad[mid] ^= 0xff;
    bad.push(0xaa);
    for p in [&[][..], &delta[..delta.len() - 1], &bad] {
        assert!(apply_layer_delta(&mut peer, p).is_err());
    }
}

#[test]
fn overlay_waypoint_codec_sync_and_corrupt_payload_rejection() {
    let mk = |k, p, n, sec, r, st, rem| SiteOverlayNode::new(k, p, n, sec, r, st, Some(rem), 100);
    let sec = vec!["silver".into(), "copper".into(), "".into()];
    let dep = mk(Deposit, FAR_POS, "copper", sec, 24, VeinStatus::Active, 90);
    assert_eq!(dep.secondary, vec!["silver".to_owned()]);
    let fld = mk(
        FluidField,
        [8, 0, -8],
        "brine",
        vec![],
        16,
        VeinStatus::Pending,
        500,
    );
    let mut save = SurveyOverlaySave::default();
    save.overlay.upsert(dep.clone());
    save.overlay.upsert(fld.clone());
    save.waypoints.pin_with_label(&dep, "far-copper", 120);
    save.waypoints.pin_node(&fld, 120);
    assert!(save.waypoints.remove(&fld.key(), 150));
    assert_eq!(save.waypoints.active_len(), 1);
    let mut layer = Layer::default();
    record_survey_meta(&mut layer, dep.key(), 3, None, Some(rd(0, 200))).unwrap();
    save.overlay.sync_from_layer(&layer);
    assert_eq!(
        save.overlay.get(&dep.key()).unwrap().status,
        VeinStatus::Depleted
    );
    let bytes = save.save_state();
    assert_eq!(save.domain(), OVERLAY_DOMAIN);
    let mut restored = SurveyOverlaySave::default();
    restored.load_state(&bytes).unwrap();
    assert_eq!(save, restored);
    let (mut bad_ver, mut trailing) = (bytes.clone(), bytes.clone());
    bad_ver[0] = 99;
    trailing.push(1);
    for p in [&[][..], &bytes[..bytes.len() - 1], &bad_ver, &trailing] {
        assert!(restored.load_state(p).is_err());
    }
    let (ov, wp) = (save.overlay.encode(), save.waypoints.encode());
    assert!(OverlayLayer::decode(&ov[..ov.len() - 1]).is_err());
    assert!(VeinWaypointBook::decode(&wp[..wp.len() - 1]).is_err());
    let statuses = Some(BTreeSet::from([VeinStatus::Depleted]));
    let filter = OverlayFilter {
        statuses,
        ..Default::default()
    };
    let rect = RectQuery::from_corners([FAR - 10, -FAR - 40], [FAR + 60, -FAR + 10]);
    let hits = save.overlay.query_rect(rect, &filter);
    assert_eq!((hits.len(), hits[0].key()), (1, dep.key()));
}

#[test]
fn step_size_determinism_and_far_coord_isolation() {
    let run_case = |tick_ms: u32, steps: &[u64]| {
        let mut w = build_world(true, tick_ms);
        exec(&mut w, 3, "discover deposit 0 10 0").unwrap();
        exec(&mut w, 3, &format!("discover deposit {FAR} -24 {}", -FAR)).unwrap();
        exec(&mut w, 3, "reveal 0 0 1").unwrap();
        exec(&mut w, 3, &format!("reveal {FAR} {} 0", -FAR)).unwrap();
        for dt in steps {
            w.advance(*dt).unwrap();
        }
        assert_eq!(
            snap(&w).project(3, sk(Deposit, [0, 10, 0])).unwrap().level,
            1
        );
        assert_eq!(
            snap(&w)
                .project(3, sk(Deposit, [FAR, -24, -FAR]))
                .unwrap()
                .level,
            1
        );
        assert!(snap(&w).seen(3, [FAR, -FAR]));
        assert!(!snap(&w).seen(3, [FAR + 1, -FAR]));
        let mut store = MemoryStore::default();
        w.save(&mut store).unwrap();
        let mut next = build_world(true, tick_ms);
        next.load(&mut store).unwrap();
        assert_eq!(w.digest(), next.digest());
        (w.digest(), snap(&w).clone())
    };
    let (d0, s0) = run_case(20, &[1000]);
    for (tick_ms, steps) in [(50, &[10u64, 90, 900][..]), (100, &[1, 2, 3, 994][..])] {
        let (d1, s1) = run_case(tick_ms, steps);
        assert_eq!((d0, &s0), (d1, &s1));
    }
}
