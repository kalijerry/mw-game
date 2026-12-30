//! 模组层年表记录查询联动、编解码与非法载荷拒收、步长无关确定性及 64 位远坐标隔离测试。

use mw_bridge::Outbox;
use mw_chronicle::{Chronicle, DEFAULT_RETENTION_MS};
use mw_mod_chronicle::{
    ChronicleChanged, ChronicleModule, ChronicleSnapshot, Delivery, CHRONICLE_ID, MANIFEST,
};
use mw_runtime::{
    BuildError, Builder, Context, Coord, MemoryStore, Module, ModuleSet, RawCmd, Reader, Stage,
    StateStore, System, Wake, World, WorldConfig,
};

const FAR_X: Coord = 10_000_000_000;
const FAR_Y: Coord = 5_000_000_000;
const FAR_Z: Coord = -8_000_000_000;
const FAR_X_ALIAS: Coord = FAR_X + (1_i64 << 32);

fn build_world(tick_ms: u32, with_sub: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(ChronicleModule);
    if with_sub {
        set.add(EventSub::default());
    }
    let threads = 1;
    set.build(WorldConfig {
        seed: 42,
        tick_ms,
        threads,
    })
    .unwrap()
}
fn roundtrip(w: &World, tick_ms: u32) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut loaded = build_world(tick_ms, false);
    loaded.load(&mut store).unwrap();
    loaded
}
fn send(w: &mut World, player: u64, op: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
    let (target, expected_revision, payload) = (
        CHRONICLE_ID.into(),
        w.revision(CHRONICLE_ID).unwrap(),
        payload.to_vec(),
    );
    w.submit(RawCmd {
        target,
        player,
        op,
        expected_revision,
        payload,
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}
fn cmd(w: &mut World, player: u64, op: u64, text: &str) -> Result<Vec<u8>, String> {
    send(w, player, op, text.as_bytes())
}
fn run_batch(w: &mut World, op_base: u64, batch: &str) {
    for (i, c) in batch.split('|').enumerate() {
        cmd(w, 0, op_base + i as u64, c).unwrap();
    }
}
fn snap(w: &World) -> &ChronicleSnapshot {
    w.snapshot::<ChronicleSnapshot>().unwrap().1
}
type Row = (u64, [Coord; 3], String);
fn decode_rows(bytes: &[u8], anchored: bool) -> (Option<(u64, u64)>, Vec<Row>) {
    let mut r = Reader::new(bytes);
    let anchor = anchored.then(|| (r.u64().unwrap(), r.u64().unwrap()));
    let n = r.u32().unwrap() as usize;
    let rows = (0..n)
        .map(|_| {
            (
                r.u64().unwrap(),
                r.coords().unwrap(),
                r.str().unwrap().into(),
            )
        })
        .collect();
    assert!(r.is_empty());
    (anchor, rows)
}

#[derive(Clone, Default)]
struct EventSub(Vec<ChronicleChanged>, Vec<Delivery>);

impl System for EventSub {
    type Snapshot = (Vec<ChronicleChanged>, Vec<Delivery>);
    fn name(&self) -> &'static str {
        "base:chronicle_wiring_sub"
    }
    fn stage(&self) -> Stage {
        Stage::PostSim
    }
    fn first_wake(&self) -> Wake {
        Wake::At(1)
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let before = (self.0.len(), self.1.len());
        self.0
            .extend(ctx.events::<ChronicleChanged>().map(|(_, e)| e.clone()));
        self.1
            .extend(ctx.events::<Delivery>().map(|(_, e)| e.clone()));
        if (self.0.len(), self.1.len()) != before {
            ctx.changed();
        }
        Wake::EveryTick
    }
    fn snapshot(&self) -> Self::Snapshot {
        (self.0.clone(), self.1.clone())
    }
    fn save(&self) -> Vec<u8> {
        vec![]
    }
    fn restore(&self, _: u32, _: &[u8]) -> Result<Self, String> {
        Ok(Self::default())
    }
}

impl Module for EventSub {
    fn id(&self) -> &'static str {
        "base:chronicle_wiring_sub"
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Self::default())
    }
}

fn check_sub_codecs() {
    let cb = Chronicle::new(16).encode();
    let ct = [cb.as_slice(), &[1]].concat();
    assert_eq!(Chronicle::decode(&cb).unwrap().query(1, 0, 200).len(), 0);
    for bad in [&[][..], &cb[..cb.len() / 2], &ct] {
        assert!(Chronicle::decode(bad).is_err());
    }
    let bb = Outbox::new().encode();
    let bt = [bb.as_slice(), &[1]].concat();
    assert_eq!(Outbox::decode(&bb).unwrap().poll(100, 0).len(), 0);
    for bad in [&[][..], &bb[..bb.len() / 2], &bt] {
        assert!(Outbox::decode(bad).is_err());
    }
}

#[test]
fn manifest_history_query_views_events_and_retention_prune() {
    assert_eq!(MANIFEST.id, "chronicle");
    assert_eq!(MANIFEST.domains, &[CHRONICLE_ID][..]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let mut w = build_world(50, true);
    run_batch(
        &mut w,
        1,
        "base 1 alpha 11|base 2 beta 22|stock 1 base:wire 19|stock 2 base:plate 7|\
         record 1 1 2 3 base:stone|record 2 4 5 6 base:glass|notify 1 1 back 1|notify 2 1 request 3",
    );
    assert!(cmd(&mut w, 0, 9, "rebuild 1 0").is_err());
    w.advance(60_000).unwrap();
    cmd(&mut w, 0, 10, "anchor 1 501").unwrap();
    w.advance(10).unwrap();
    cmd(&mut w, 0, 11, "record 1 1 2 3 base:steel").unwrap();
    w.advance(50).unwrap();

    let h = decode_rows(&cmd(&mut w, 0, 12, "history 1 0 70000").unwrap(), false).1;
    assert_eq!((h.len(), h[0].0, h[1].2.as_str()), (2, 0, "base:steel"));
    let rb = decode_rows(&cmd(&mut w, 0, 13, "rebuild 1 70000").unwrap(), true);
    assert_eq!(rb.0, Some((60_000, 501)));
    assert_eq!(rb.1, vec![(60_010, [1, 2, 3], "base:steel".into())]);

    let mark = (w.digest(), w.revision(CHRONICLE_ID).unwrap());
    let s = snap(&w);
    assert_eq!(s.visible(0).count(), 0);
    let vis: Vec<_> = s.visible(11).collect();
    assert_eq!(vis.len(), 1);
    assert_eq!((vis[0].id, vis[0].name.as_str()), (1, "alpha"));
    assert_eq!(vis[0].recent[0], (60_010, "base:steel".into()));
    assert_eq!(s.visible(22).next().unwrap().name, "beta");
    assert_eq!(s.query(11, "!库存 base:wire alpha").unwrap(), "19");
    assert!(s.query(11, "!基地 beta").is_err());
    assert_eq!(s.pending_deliveries().count(), 2);
    assert_eq!((w.digest(), w.revision(CHRONICLE_ID).unwrap()), mark);

    let reply = String::from_utf8(cmd(&mut w, 11, 1, "!基地 alpha").unwrap()).unwrap();
    assert_eq!(reply, snap(&w).query(11, "!基地 alpha").unwrap());
    cmd(&mut w, 0, 14, "ack 1 1").unwrap();
    assert_eq!(snap(&w).pending_deliveries().count(), 1);

    let (ev, del) = w
        .snapshot::<(Vec<ChronicleChanged>, Vec<Delivery>)>()
        .unwrap()
        .1;
    assert!(ev.iter().any(|e| e.base == 1 && e.changes == 2));
    assert!(del.iter().any(|d| d.base == 1) && del.iter().any(|d| d.base == 2));
    let mut pw = build_world(50, false);
    run_batch(&mut pw, 1, "base 1 p 11|record 1 1 2 3 base:stone");
    pw.advance(DEFAULT_RETENTION_MS + 1000).unwrap();
    assert_eq!(snap(&pw).bases[&1].changes, 0);
}

#[test]
fn codec_roundtrip_corruption_truncation_and_illegal_payload_rejection() {
    let mut w = build_world(50, false);
    run_batch(
        &mut w,
        1,
        "base 1 alpha 11|stock 1 base:wire 25|anchor 1 7|record 1 10 20 30 base:stone|notify 1 1 full 2",
    );
    w.advance(3500).unwrap();

    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut restored = build_world(50, false);
    restored.load(&mut store).unwrap();
    assert_eq!(w.digest(), restored.digest());
    assert_eq!(snap(&w).bases, snap(&restored).bases);

    let bk = CHRONICLE_ID.replace(':', "-");
    let key = [bk.clone(), format!("{bk}_alt")]
        .into_iter()
        .find(|k| store.read_state(k).unwrap().is_some())
        .unwrap();
    let raw = store.read_state(&key).unwrap().unwrap();
    let (mut flip, mut tail) = (raw.clone(), raw.clone());
    flip[raw.len() / 2] ^= 0xFF;
    tail.push(0x5A);
    for bad in [vec![], raw[..raw.len() / 2].to_vec(), flip, tail] {
        let mut s = store.clone();
        s.write_state(&key, &bad).unwrap();
        assert!(build_world(50, false).load(&mut s).is_err());
    }
    check_sub_codecs();

    let digest = w.digest();
    assert!(send(&mut w, 0, 100, &[0xFF, 0xFE]).is_err());
    let bad_host = "|unknown 1|base nope alpha 11|base 3 !bad 11|base 3 gamma 0|\
        base 1 dup 12|base 4 alpha 12|grant 99 12|grant 1 0|stock 1 BadKey 5|\
        record 1 0 0 0 BadKey|notify 1 2 bogus 1|notify 1 0 lost 1|ack 1 0|ack 1 999|!基地 alpha";
    for (i, text) in bad_host.split('|').enumerate() {
        assert!(cmd(&mut w, 0, 200 + i as u64, text).is_err(), "{text}");
    }
    assert!(cmd(&mut w, 11, 300, "!库存 BadKey alpha").is_err());
    assert_eq!(w.digest(), digest);
}

#[test]
fn step_size_independent_determinism_and_far_coords_isolation() {
    let batch = "base 1 alpha 11|base 2 beta 22|stock 1 base:wire 10|\
        anchor 1 77|record 1 1 2 3 base:stone|notify 1 1 done 2|notify 2 1 late 4";
    let plans: &[(u32, &[u64])] = &[
        (10, &[6000]),
        (25, &[1000, 1000, 1000, 3000]),
        (50, &[750, 2250, 1500, 1500]),
        (100, &[3000, 3000]),
        (250, &[2000, 2000, 2000]),
    ];
    let mut ref_state = None;
    for &(tick_ms, steps) in plans {
        let mut w = build_world(tick_ms, false);
        run_batch(&mut w, 1, batch);
        cmd(&mut w, 11, 10, "!库存 base:wire alpha").unwrap();
        for (idx, &dt) in steps.iter().enumerate() {
            w.advance(dt).unwrap();
            if idx == 0 && steps.len() > 2 {
                w = roundtrip(&w, tick_ms);
            }
        }
        let d = (w.digest(), snap(&w).bases.clone());
        if let Some(ref exp) = ref_state {
            assert_eq!(&d, exp, "tick_ms={tick_ms} steps={steps:?}");
        } else {
            ref_state = Some(d);
        }
    }

    let mut w = build_world(50, false);
    let far = format!(
        "base 1 alpha 11|base 2 beta 22|anchor 1 77|\
         record 1 {FAR_X} {FAR_Y} {FAR_Z} base:stone|\
         record 1 {FAR_X_ALIAS} {FAR_Y} {FAR_Z} base:glass|\
         record 2 {FAR_X} {FAR_Y} {FAR_Z} base:steel"
    );
    run_batch(&mut w, 1, &far);
    let mut restored = roundtrip(&w, 50);
    let b1 = cmd(&mut restored, 0, 10, "history 1 0 1000").unwrap();
    let b2 = cmd(&mut restored, 0, 11, "history 2 0 1000").unwrap();
    let (r1, r2) = (decode_rows(&b1, false).1, decode_rows(&b2, false).1);
    assert_eq!((r1.len(), r1[0].1), (2, [FAR_X, FAR_Y, FAR_Z]));
    assert_eq!(r1[1].1, [FAR_X_ALIAS, FAR_Y, FAR_Z]);
    assert_eq!(r2, vec![(0, [FAR_X, FAR_Y, FAR_Z], "base:steel".into())]);
}
