//! 世界扩展模组联动集成测试：宿主源绑定、档案与罗盘命令、矿脉注册、编解码拒收、步长无关性与远坐标隔离。

use mw_mod_worldext::{
    compass, decode_marks, Generators, WorldExtModule, WorldExtSnapshot, EXTENDED, LEGACY,
    MANIFEST, WORLDEXT_ID,
};
use mw_ruins::{ruin_anchors_in, ruin_reach, ArchiveKind, RuinConfig};
use mw_runtime::{ModuleSet, RawCmd, StateStore, StoreError, World, WorldConfig};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, HORIZONTAL_LIMIT};
use mw_worldgen::{access::digest, vein_pipeline_v2::has_veins_v2};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

const SEED: u64 = 42;
const SEED_I64: i64 = 42;
const FAR_CX: Coord = 5_000_000_000;
const EDGE: Coord = HORIZONTAL_LIMIT / 16;

type Hook = Arc<dyn Fn(&str, ChunkPos) -> Result<Option<Chunk>, String> + Send + Sync>;

#[derive(Clone, Default)]
struct Store(BTreeMap<String, Vec<u8>>);

impl StateStore for Store {
    fn read_state(&mut self, d: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.get(d).cloned())
    }
    fn write_state(&mut self, d: &str, b: &[u8]) -> Result<(), StoreError> {
        self.0.insert(d.to_owned(), b.to_vec());
        Ok(())
    }
}

fn cfg(seed: u64) -> WorldConfig {
    WorldConfig {
        seed,
        threads: 1,
        ..Default::default()
    }
}

fn world_bare(seed: u64) -> World {
    let mut s = ModuleSet::new();
    s.add(WorldExtModule);
    s.build(cfg(seed)).unwrap()
}

fn world_src(seed: u64, gen: Arc<Generators>, pin: Option<u32>, hook: Hook) -> World {
    let mut s = ModuleSet::new();
    s.add(WorldExtModule::with_source(gen, pin, move |r, p| {
        hook(r, p)
    }));
    s.build(cfg(seed)).unwrap()
}

fn run_raw(w: &mut World, player: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
    let rev = w.revision(WORLDEXT_ID).unwrap();
    let before = w.digest();
    let cmd = RawCmd {
        target: WORLDEXT_ID.into(),
        player,
        op: rev + 1,
        expected_revision: rev,
        payload: payload.to_vec(),
    };
    match w.submit(cmd.clone()) {
        Ok(r) => {
            let after = w.digest();
            assert_eq!(w.submit(cmd).unwrap(), r);
            assert_eq!(after, w.digest());
            Ok(r.output)
        }
        Err(e) => {
            assert_eq!(before, w.digest());
            Err(format!("{e:?}"))
        }
    }
}

fn run(w: &mut World, p: u64, text: &str) -> Result<Vec<u8>, String> {
    run_raw(w, p, text.as_bytes())
}

fn latest(w: &World) -> (ChunkPos, u64) {
    let snap = w.snapshot::<WorldExtSnapshot>().unwrap().1;
    let g = &snap.latest.as_ref().unwrap().0;
    (g.pos, g.digest)
}

fn find_archive(gen: &Generators, kind: ArchiveKind) -> ([Coord; 3], [Coord; 2]) {
    let key = match kind {
        ArchiveKind::Near => "base:ruin_archive",
        ArchiveKind::Far => "base:ruin_archive_far",
        ArchiveKind::Deep => "base:ruin_archive_deep",
    };
    let (target, r) = (gen.blocks().lookup(key).unwrap(), ruin_reach());
    let h = gen.region(EXTENDED, "home").unwrap().height.as_ref();
    let span = |lo: Coord, hi: Coord| lo.div_euclid(16)..=hi.div_euclid(16);
    for a in ruin_anchors_in(&RuinConfig::default(), SEED_I64, h, [-600; 2], [600; 2]) {
        for cy in span(a.surface - 24, a.surface + 3) {
            for cz in span(a.z - r, a.z + r) {
                for cx in span(a.x - r, a.x + r) {
                    let cpos = ChunkPos::new(cx, cy, cz);
                    let c = gen.load_or_generate(EXTENDED, "home", cpos, None).unwrap();
                    let hit = c.iter().find(|&(_, b)| b == target).map(|(lp, _)| lp);
                    if let Some(lp) = hit {
                        let [wx, wy, wz] = [cx * 16, cy * 16, cz * 16];
                        let wp = [
                            wx + Coord::from(lp.x),
                            wy + Coord::from(lp.y),
                            wz + Coord::from(lp.z),
                        ];
                        return (wp, [a.x, a.z]);
                    }
                }
            }
        }
    }
    panic!("未找到遗迹档案柜 {key}");
}

#[test]
fn manifest_and_host_builder_validation() {
    assert_eq!(MANIFEST.id, "worldext");
    assert_eq!(MANIFEST.domains, &[WORLDEXT_ID]);
    assert_eq!(MANIFEST.namespaces, &["worldext"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let gen = Arc::new(Generators::new(SEED_I64).unwrap());
    let build = |seed, pin| {
        let mut s = ModuleSet::new();
        s.add(WorldExtModule::with_source(gen.clone(), pin, |_, _| {
            Ok(None)
        }));
        s.build(cfg(seed))
    };
    assert!(build(SEED + 1, Some(EXTENDED)).is_err());
    assert!(build(SEED, Some(99)).is_err());

    let mut host = Generators::for_host(SEED_I64, None, &["test_device"]).unwrap();
    assert!(host.blocks().lookup("test_device").is_some());
    assert!(host.blocks().lookup("base:ruin_archive").is_some());
    assert!(host.restore_overrides("not-valid-overrides").is_err());
    assert!(host.ruin_remnants(LEGACY, [0, 0], 600).is_empty());
    assert!(!host.ruin_remnants(EXTENDED, [0, 0], 600).is_empty());
}

#[test]
fn source_override_and_command_rejection() {
    let gen = Arc::new(Generators::new(SEED_I64).unwrap());
    let fail = Arc::new(Mutex::new(false));
    let fail_ref = fail.clone();
    let edited = Chunk::filled(BlockId(9));
    let edited_d = digest(&edited);
    let target = ChunkPos::new(1, 2, 3);
    let hook: Hook = Arc::new(move |r, p| {
        if *fail_ref.lock().unwrap() {
            return Err("存储源读取失败".into());
        }
        Ok((r == "home" && p == target).then(|| edited.clone()))
    });
    let mut w = world_src(SEED, gen, Some(EXTENDED), hook);
    let out = run(&mut w, 1, "generate home 1 2 3").unwrap();
    assert_eq!(u64::from_le_bytes(out.try_into().unwrap()), edited_d);
    assert_eq!(latest(&w), (target, edited_d));

    *fail.lock().unwrap() = true;
    assert!(run(&mut w, 1, "generate home 0 2 0").is_err());
    *fail.lock().unwrap() = false;
    assert!(run_raw(&mut w, 1, &[0xff, 0xfe]).is_err());
    for bad in ["open 2", "generate unknown 0 2 0", "generate home abc 2 0"] {
        assert!(run(&mut w, 1, bad).is_err(), "{bad}");
    }

    let mut bare = world_bare(SEED);
    for bad in ["compass 0 0", "open 3"] {
        assert!(run(&mut bare, 1, bad).is_err(), "{bad}");
    }
    run(&mut bare, 1, "open 2").unwrap();
    assert!(run(&mut bare, 1, "open 1").is_err());
}

#[test]
fn archive_and_compass_wiring_with_removal_guard() {
    let gen = Arc::new(Generators::new(SEED_I64).unwrap());
    let home = gen.region(EXTENDED, "home").unwrap();
    let none: Hook = Arc::new(|_, _| Ok(None));
    let mut w = world_src(SEED, gen.clone(), Some(EXTENDED), none);
    for (kind, lvl) in [
        (ArchiveKind::Near, 1),
        (ArchiveKind::Far, 1),
        (ArchiveKind::Deep, 2),
    ] {
        let (p, ruin) = find_archive(&gen, kind);
        let raw = run(&mut w, 7, &format!("archive {} {} {}", p[0], p[1], p[2])).unwrap();
        let got = decode_marks(&raw).unwrap();
        assert_eq!(got, gen.archive_marks(kind, ruin).unwrap());
        assert!(got.iter().all(|m| m.level == lvl));
        let b = run(&mut w, 7, &format!("compass {} {}", ruin[0], ruin[1])).unwrap();
        let want = compass(SEED_I64, home.height.as_ref(), ruin).map(|x| x.0);
        assert_eq!(b.first().copied(), want);
    }
    assert!(run(&mut w, 7, "archive 0 200 0").is_err());
    w.step().unwrap();

    let (p, _) = find_archive(&gen, ArchiveKind::Near);
    let gone = BlockPos::new(p[0], p[1], p[2]).chunk();
    let hook: Hook =
        Arc::new(move |r, c| Ok((r == "home" && c == gone).then(|| Chunk::filled(mw_world::AIR))));
    let mut removed = world_src(SEED, gen, Some(EXTENDED), hook);
    let text = format!("archive {} {} {}", p[0], p[1], p[2]);
    assert!(run(&mut removed, 7, &text).is_err());
}

#[test]
fn region_v2_veins_and_far_64bit_coord_isolation() {
    let gen = Arc::new(Generators::new(SEED_I64).unwrap());
    let (origin, far) = (ChunkPos::new(0, 2, 0), ChunkPos::new(FAR_CX, 2, -FAR_CX));
    assert!(FAR_CX > Coord::from(i32::MAX));
    for name in ["home", "near", "far", "deep"] {
        let v2 = gen.region_v2_veins(SEED_I64, name).unwrap();
        assert!(has_veins_v2(&v2));
        let (dn, df) = (digest(&v2.chunk(origin)), digest(&v2.chunk(far)));
        assert_eq!(df, digest(&v2.chunk(far)));
        assert_ne!(dn, df, "{name}");
    }
    assert!(gen
        .load_or_generate(EXTENDED, "home", ChunkPos::new(EDGE, 0, 0), None)
        .is_ok());
    for bad in [EDGE + 1, -EDGE - 2, Coord::MAX, Coord::MIN] {
        assert!(gen
            .load_or_generate(EXTENDED, "home", ChunkPos::new(bad, 0, 0), None)
            .is_err());
    }
    let mut w = world_src(SEED, gen, Some(EXTENDED), Arc::new(|_, _| Ok(None)));
    let out = run(&mut w, 1, &format!("generate home {FAR_CX} 2 {}", -FAR_CX)).unwrap();
    assert_eq!(
        latest(&w),
        (far, u64::from_le_bytes(out.try_into().unwrap()))
    );
}

#[test]
fn state_codec_roundtrip_rejections_and_step_determinism() {
    let mut w = world_bare(SEED);
    run(&mut w, 1, "open 2").unwrap();
    run(&mut w, 1, &format!("generate home {FAR_CX} 2 0")).unwrap();
    let mut store = Store::default();
    w.save(&mut store).unwrap();

    let (mut single, mut multi) = (world_bare(SEED), world_bare(SEED));
    single.load(&mut store).unwrap();
    multi.load(&mut store).unwrap();
    assert_eq!(single.digest(), w.digest());
    single.advance(120).unwrap();
    for dt in [5, 17, 98] {
        multi.advance(dt).unwrap();
    }
    assert_eq!(single.digest(), multi.digest());

    assert!(world_bare(SEED + 1).load(&mut store).is_err());
    let gen = Arc::new(Generators::new(SEED_I64).unwrap());
    let none: Hook = Arc::new(|_, _| Ok(None));
    assert!(world_src(SEED, gen.clone(), Some(LEGACY), none)
        .load(&mut store)
        .is_err());

    let (edited, pos) = (Chunk::filled(BlockId(12)), ChunkPos::new(FAR_CX, 2, 0));
    let hook: Hook = Arc::new(move |r, p| Ok((r == "home" && p == pos).then(|| edited.clone())));
    let mut with_edit = world_src(SEED, gen, Some(EXTENDED), hook);
    with_edit.load(&mut store).unwrap();
    assert_eq!(latest(&with_edit).1, digest(&Chunk::filled(BlockId(12))));

    let key = store
        .0
        .keys()
        .find(|k| k.starts_with("base-worldext"))
        .unwrap()
        .clone();
    let ops: [fn(&mut Vec<u8>); 3] = [
        |v| v.truncate(v.len().saturating_sub(3)),
        |v| v.push(0xaa),
        |v| v.last_mut().into_iter().for_each(|b| *b ^= 0xff),
    ];
    for op in ops {
        let mut bad = store.clone();
        op(bad.0.get_mut(&key).unwrap());
        assert!(world_bare(SEED).load(&mut bad).is_err());
    }
    assert!(decode_marks(&[0xff, 0xfe]).is_err());
    for bad in [
        "1 2 3 1",
        "1 2 3 1 ore extra",
        "x 2 3 1 ore",
        "1 2 3 nope ore",
    ] {
        assert!(decode_marks(bad.as_bytes()).is_err(), "{bad}");
    }
}
