//! 终境模组清单校验、多设备产线联动、编解码健壮性、步长确定性及 64 位远坐标隔离测试。
#![forbid(unsafe_code)]

use mw_endgame::vault_tower::{capacity_units, MAX_LAYERS};
use mw_mod_endgame::{EndgameModule, EndgameSnapshot, Reading, Status, ENDGAME_ID, MANIFEST};
use mw_runtime::{
    BlockPos, Coord, MemoryStore, ModuleSet, RawCmd, SemVer, StateStore, World, WorldConfig, Writer,
};

const FAR: Coord = 1_i64 << 40;
const DOMAIN_KEY: &str = "base-endgame";
const META_KEY: &str = "runtime-meta";
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn world(tick_ms: u32, threads: usize) -> World {
    let cfg = WorldConfig {
        seed: 42,
        tick_ms,
        threads,
    };
    ModuleSet::new().add(EndgameModule).build(cfg).unwrap()
}

fn raw_cmd(w: &World, op: u64, body: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        target: ENDGAME_ID.into(),
        payload: body.as_bytes().to_vec(),
        expected_revision: w.revision(ENDGAME_ID).unwrap(),
    }
}

fn submit(w: &mut World, op: u64, body: &str) -> Vec<u8> {
    let c = raw_cmd(w, op, body);
    let reply = w.submit(c.clone()).unwrap();
    assert_eq!(w.submit(c).unwrap(), reply, "幂等重提: {body}");
    reply.output
}

fn cmd_seq(w: &mut World, start: u64, batch: &str, ok: bool) {
    for (i, body) in batch.split(';').enumerate() {
        let res = w.submit(raw_cmd(w, start + i as u64, body));
        assert_eq!(res.is_ok(), ok, "{body}: {res:?}");
    }
}

fn view(w: &World) -> &EndgameSnapshot {
    w.snapshot::<EndgameSnapshot>().unwrap().1
}

fn reading(w: &World, x: Coord, y: Coord, z: Coord) -> &Reading {
    &view(w)[&BlockPos::new(x, y, z)]
}

fn decode_pair(bytes: &[u8]) -> (u64, u64) {
    assert_eq!(bytes.len(), 16, "take 应返回两个小端 u64");
    (
        u64::from_le_bytes(bytes[0..8].try_into().unwrap()),
        u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
    )
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    bytes.iter().fold(FNV_OFFSET, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(FNV_PRIME)
    })
}

fn store_with_domain(base: &MemoryStore, orig: &[u8], replacement: Vec<u8>) -> MemoryStore {
    let mut s = base.clone();
    let (old_sum, new_sum) = (
        fnv1a64(orig).to_le_bytes(),
        fnv1a64(&replacement).to_le_bytes(),
    );
    let mut meta = s.read_state(META_KEY).unwrap().unwrap();
    let pos = meta.windows(8).position(|w| w == old_sum).unwrap();
    meta[pos..pos + 8].copy_from_slice(&new_sum);
    s.write_state(META_KEY, &meta).unwrap();
    s.write_state(DOMAIN_KEY, &replacement).unwrap();
    s
}

fn wrap_domain(version: u32, payload: &[u8]) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(version).bytes(payload);
    w.finish()
}

fn single_site(pos: [Coord; 3], device: &[u8]) -> Vec<u8> {
    let mut sites = Writer::new();
    sites.u32(1).coords(pos).u64(0).bytes(device);
    wrap_domain(1, &sites.finish())
}

fn tower_bytes(supply: u64, layers: u8, stored: u64, demand: u64) -> Vec<u8> {
    let mut w = Writer::new();
    w.u64(supply)
        .str("tower")
        .u8(layers)
        .u64(stored)
        .u64(demand)
        .u64(0)
        .u64(0);
    w.finish()
}

#[test]
fn manifest_and_command_validation_reject_illegal_inputs() {
    assert_eq!(MANIFEST.id, "endgame");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["endgame"]);
    assert_eq!(MANIFEST.domains, &[ENDGAME_ID]);

    let mut w = world(50, 1);
    let bad_place = "place 0 0 0 collector 0;place 0 0 0 collector 1025;place 0 0 0 tower 0;\
        place 0 0 0 tower 9;place 0 0 0 unknown;place 0 0 0 resolver 1";
    cmd_seq(&mut w, 1, bad_place, false);
    let ok = "place 0 0 0 collector 2;place 1 0 0 resolver;\
        place 2 0 0 catalyst;place 3 0 0 tower 8";
    cmd_seq(&mut w, 10, ok, true);
    let bad_ops = "feed 0 0 0 1 100;order 0 0 0 1;demand 0 0 0 10;layer 0 0 0 add;\
        take 2 0 0;take 3 0 0;order 3 0 0 1;demand 1 0 0 10;layer 3 0 0 add;layer 3 0 0 bogus;\
        power 0 0 0 -1;power 0 0 0 4294967296;feed 1 0 0 4294967296 1;order 2 0 0 4294967296";
    cmd_seq(&mut w, 20, bad_ops, false);
    assert_eq!(reading(&w, 0, 0, 0).supply, 0);
    assert_eq!(reading(&w, 3, 0, 0).status, Status::Tower(MAX_LAYERS, 0, 0));
    cmd_seq(&mut w, 40, "layer 3 0 0 remove", true);
    assert_eq!(
        reading(&w, 3, 0, 0).status,
        Status::Tower(MAX_LAYERS - 1, 0, 0)
    );
}

#[test]
fn multi_device_line_wiring_take_replies_and_regen() {
    let mut w = world(50, 1);
    let setup = "place 0 0 0 collector 2;power 0 0 0 40;place 1 0 0 resolver;\
        feed 1 0 0 1 200000;power 1 0 0 2000;place 2 0 0 catalyst;order 2 0 0 2;\
        power 2 0 0 50;place 3 0 0 tower 1;layer 3 0 0 add;power 3 0 0 2000";
    cmd_seq(&mut w, 1, setup, true);

    w.advance(150_000).unwrap();
    assert_eq!(decode_pair(&submit(&mut w, 20, "take 0 0 0")), (1, 0));
    assert_eq!(decode_pair(&submit(&mut w, 21, "take 0 0 0")), (0, 0));
    assert_eq!(reading(&w, 0, 0, 0).status, Status::Collector(0, 0));

    w.advance(450_000).unwrap();
    let (products, hot_fluid) = decode_pair(&submit(&mut w, 22, "take 1 0 0"));
    assert!(products > 0 && hot_fluid > 0);
    assert_eq!(decode_pair(&submit(&mut w, 23, "take 1 0 0")), (0, 0));
    assert!(matches!(reading(&w, 1, 0, 0).status, Status::Resolver(1, 0, 0, s) if s > 0));
    assert_eq!(
        reading(&w, 2, 0, 0).status,
        Status::Catalyst(2, 0, 0, 4800, 0)
    );

    cmd_seq(&mut w, 30, "power 3 0 0 0;demand 3 0 0 5000", true);
    w.advance(5_000).unwrap();
    assert!(matches!(
        reading(&w, 3, 0, 0).status,
        Status::Tower(2, st, d) if d > 0 && st < capacity_units(2) * 1000
    ));
}

#[test]
fn codec_roundtrip_and_invalid_payload_rejection() {
    let mut w = world(50, 1);
    let setup = "place 0 0 0 collector 2;power 0 0 0 40;place 1 0 0 resolver;\
        feed 1 0 0 2 200000;power 1 0 0 2000;place 2 0 0 catalyst;order 2 0 0 2;\
        power 2 0 0 50;place 3 0 0 tower 2;power 3 0 0 5000;demand 3 0 0 1000";
    cmd_seq(&mut w, 1, setup, true);
    w.advance(19_000).unwrap();

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let orig = store.read_state(DOMAIN_KEY).unwrap().unwrap();
    let mut reloaded = world(1, 2);
    reloaded.load(&mut store).unwrap();
    assert_eq!((view(&w), w.digest()), (view(&reloaded), reloaded.digest()));
    let mut resaved = MemoryStore::default();
    reloaded.save(&mut resaved).unwrap();
    assert_eq!(resaved.read_state(DOMAIN_KEY).unwrap().unwrap(), orig);

    // 未更新元数据时破坏任意字节应被校验和拒收。
    let (mut bad_sum, mut flipped) = (store.clone(), orig.clone());
    *flipped.last_mut().unwrap() ^= 0x55;
    bad_sum.write_state(DOMAIN_KEY, &flipped).unwrap();
    assert!(world(50, 1).load(&mut bad_sum).is_err());

    let reject = |payload: Vec<u8>, label: &str| {
        let mut s = store_with_domain(&store, &orig, payload);
        assert!(world(50, 1).load(&mut s).is_err(), "应拒收: {label}");
    };
    reject(Vec::new(), "空字节");
    for cut in [1, 4, 8, orig.len() / 2, orig.len() - 1] {
        reject(orig[..cut].to_vec(), &format!("截断至 {cut}"));
    }
    let mut trailing = orig.clone();
    trailing.push(0);
    reject(trailing, "外层尾部多余字节");

    let (p, u32_over, cap_over) = (
        [0, 0, 0],
        u64::from(u32::MAX) + 1,
        capacity_units(1) * 1000 + 1,
    );
    let (mut bad_kind, mut inner_tail, mut bad_col) = (Writer::new(), Writer::new(), Writer::new());
    bad_kind.u64(0).str("relay");
    inner_tail
        .u64(0)
        .str("tower")
        .u8(1)
        .u64(0)
        .u64(0)
        .u64(0)
        .u64(0)
        .u8(7);
    bad_col.u64(0).str("collector").bytes(&[1, 2]);
    let cases = [
        (tower_bytes(u32_over, 1, 0, 0), "supply 超 u32"),
        (bad_kind.finish(), "未知设备类型"),
        (tower_bytes(0, 0, 0, 0), "储能塔 0 层"),
        (tower_bytes(0, MAX_LAYERS + 1, 0, 0), "储能塔层数超限"),
        (tower_bytes(0, 1, cap_over, 0), "储能塔存量超容"),
        (tower_bytes(0, 1, 0, u32_over), "储能塔需求超 u32"),
        (inner_tail.finish(), "设备载荷尾部多余字节"),
        (bad_col.finish(), "收集器快照截断"),
    ];
    for (dev, label) in cases {
        reject(single_site(p, &dev), label);
    }
    let ok_t = tower_bytes(0, 1, 0, 0);
    let mut dup = Writer::new();
    dup.u32(2)
        .coords(p)
        .u64(0)
        .bytes(&ok_t)
        .coords(p)
        .u64(0)
        .bytes(&ok_t);
    reject(wrap_domain(1, &dup.finish()), "重复坐标");
}

#[test]
fn step_size_independent_determinism_and_far_64bit_coord_isolation() {
    let (max, min) = (Coord::MAX, Coord::MIN);
    let setup = format!(
        "place {FAR} 0 -{FAR} collector 3;power {FAR} 0 -{FAR} 60;\
        place -{FAR} 64 {FAR} resolver;feed -{FAR} 64 {FAR} 2 200000;power -{FAR} 64 {FAR} 2000;\
        place {max} 0 {min} catalyst;order {max} 0 {min} 2;power {max} 0 {min} 50;\
        place {min} 1 {max} tower 2;power {min} 1 {max} 1000000;demand {min} 1 {max} 250000"
    );
    let run = |tick_ms: u32, threads: usize, steps: &[u64]| -> World {
        let mut w = world(tick_ms, threads);
        cmd_seq(&mut w, 1, &setup, true);
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        w
    };
    let (a, b, c) = (
        run(1, 1, &[120_000]),
        run(50, 2, &[333, 999, 18_668, 60_000, 40_000]),
        run(1_000, 4, &[1_000, 29_000, 30_000, 60_000]),
    );
    for other in [&b, &c] {
        assert_eq!((view(&a), a.digest()), (view(other), other.digest()));
        assert_eq!(a.revision(ENDGAME_ID), other.revision(ENDGAME_ID));
    }

    let (mut store, mut mid, mut resumed) =
        (MemoryStore::default(), run(50, 1, &[30_000]), world(1, 4));
    mid.save(&mut store).unwrap();
    resumed.load(&mut store).unwrap();
    mid.advance(90_000).unwrap();
    for dt in [17, 1_983, 28_000, 60_000] {
        resumed.advance(dt).unwrap();
    }
    assert_eq!((view(&a), a.digest()), (view(&resumed), resumed.digest()));

    assert_eq!(view(&a).len(), 4);
    assert!(matches!(
        reading(&a, FAR, 0, -FAR).status,
        Status::Collector(1, _)
    ));
    assert!(matches!(
        reading(&a, -FAR, 64, FAR).status,
        Status::Resolver(..)
    ));
    assert!(matches!(
        reading(&a, max, 0, min).status,
        Status::Catalyst(2, 0, 0, ..)
    ));
    assert!(matches!(reading(&a, min, 1, max).status, Status::Tower(2, _, d) if d > 0));
}
