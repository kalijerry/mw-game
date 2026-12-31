//! 自动化模组清单校验、共享通道联动、编解码健壮性、步长确定性及 64 位远坐标隔离测试。
#![forbid(unsafe_code)]

use mw_mod_automation::{
    AutomationModule, AutomationSnapshot, Connected, Desk, Lane, Lanes, Route, AUTOMATION_ID,
    MANIFEST,
};
use mw_runtime::{
    sites::Site, BlockPos, BuildError, Builder, Coord, MemoryStore, Module, ModuleSet, RawCmd,
    SemVer, World, WorldConfig, Writer,
};
use mw_steward::MAX_RULES_PER_BASE;

const FAR: Coord = 1_i64 << 40;
struct StubLogistics;
impl Module for StubLogistics {
    fn id(&self) -> &'static str {
        "base:logistics"
    }
    fn build(&self, _: &mut Builder) -> Result<(), BuildError> {
        Ok(())
    }
}
fn world(tick_ms: u32) -> World {
    let cfg = WorldConfig {
        seed: 42,
        tick_ms,
        ..WorldConfig::default()
    };
    ModuleSet::new().add(AutomationModule).build(cfg).unwrap()
}
fn cmd_all(w: &mut World, start: u64, cmds: &[&str], ok: bool) {
    for (i, body) in cmds.iter().enumerate() {
        let expected_revision = w.revision(AUTOMATION_ID).unwrap();
        let payload = body.as_bytes().to_vec();
        let raw = RawCmd {
            player: 1,
            op: start + i as u64,
            target: AUTOMATION_ID.into(),
            payload,
            expected_revision,
        };
        assert_eq!(w.submit(raw).is_ok(), ok, "{body}");
    }
}
fn view(w: &World) -> &AutomationSnapshot {
    w.snapshot::<AutomationSnapshot>().unwrap().1
}
fn lane(from: [Coord; 3], to: [Coord; 3], ms: u32) -> Lane {
    Lane { from, to, ms }
}
fn ready(path: Vec<[Coord; 3]>, travel_ms: u64) -> Route {
    Route::Ready { path, travel_ms }
}
fn bound_desk(item: u32, f: [Coord; 3], t: [Coord; 3], pkt: u32) -> Desk {
    let mut d = Desk::place(&["3", "11"]).unwrap();
    d.edit("watch", &["base:iron", "10"]).unwrap();
    let s = format!(
        "base:iron {item} {} {} {} {} {} {} {pkt}",
        f[0], f[1], f[2], t[0], t[1], t[2]
    );
    let xs: Vec<&str> = s.split_whitespace().collect();
    d.edit("bind", &xs).unwrap();
    d
}
fn hdr(paused: u8, rules: u32) -> Writer {
    let mut w = Writer::new();
    w.u32(1).u64(1).u8(paused).u32(rules);
    w
}
fn connected_sampler() -> mw_runtime::sites::Sampler<Desk> {
    let mut s = Lanes::default();
    Box::new(move |desk, _| {
        let a = lane([0, 0, 0], [10, 0, 0], 1);
        let b = lane([0, 0, 0], [5, 0, 0], 7);
        let c = lane([5, 0, 0], [10, 0, 0], 9);
        s.refresh(1_000, 1, [a, b, c]);
        let item = desk.binding().map(|x| x.item);
        desk.observe(Some(4), &mut s, |idx| match (item, idx) {
            (Some(1), 1 | 2) | (Some(2), 1) => 8,
            (Some(2), 2) => 2,
            _ => 0,
        })
    })
}

#[test]
fn manifest_and_command_validation_reject_illegal_inputs() {
    assert_eq!(MANIFEST.id, "automation");
    assert_eq!(MANIFEST.version, SemVer::new(0, 2, 0));
    assert_eq!(MANIFEST.engine_min, SemVer::new(0, 2, 0));
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());
    assert_eq!(MANIFEST.namespaces, &["automation"]);
    assert_eq!(MANIFEST.domains, &[AUTOMATION_ID]);
    let mut w = world(50);
    cmd_all(&mut w, 1, &["place 0 0 0 1"], false);
    cmd_all(&mut w, 2, &["place 0 0 0 1 7"], true);
    let long = format!("watch 0 0 0 base:{} 5", "a".repeat(124));
    let bad = [
        "stock 0 0 0 base:coal 1",
        &long,
        "node 0 0 0 0 0 0 0 4",
        "cut 0 0 0 9 0 0",
        "route 0 0 0 0 0 0 1 0 0 0",
        "bind 0 0 0 base:coal 1 0 0 0 1 0 0 2",
    ];
    cmd_all(&mut w, 3, &bad, false);
    cmd_all(&mut w, 9, &["watch 0 0 0 base:coal 10"], true);
    let bad2 = [
        "watch 0 0 0 base:coal 10",
        "bind 0 0 0 base:coal 1 2 0 0 2 0 0 3",
        "bind 0 0 0 base:coal 1 0 0 0 2 0 0 0",
    ];
    cmd_all(&mut w, 10, &bad2, false);
    cmd_all(&mut w, 13, &["watch 0 0 0 base:stone 10"], true);
    let dup = ["bind 0 0 0 base:coal 1 0 0 0 2 0 0 3"];
    cmd_all(&mut w, 14, &dup, false);
    assert_eq!(view(&w)[&BlockPos::new(0, 0, 0)].route, Route::None);
}

#[test]
fn connected_shared_lanes_wire_multiple_desks_and_lock_manual_edits() {
    let cfg = WorldConfig {
        seed: 7,
        tick_ms: 50,
        threads: 1,
    };
    let mut mods = ModuleSet::new();
    mods.add(StubLogistics).add(Connected(connected_sampler));
    let mut w = mods.build(cfg).unwrap();
    let ops = [
        "place 0 0 0 1 5",
        "watch 0 0 0 base:iron 10",
        "bind 0 0 0 base:iron 1 0 0 0 10 0 0 4",
        "place 2 0 0 1 5",
        "watch 2 0 0 base:iron 10",
        "bind 2 0 0 base:iron 2 0 0 0 10 0 0 4",
    ];
    cmd_all(&mut w, 1, &ops, true);
    let locked = [
        "watch 0 0 0 base:coal 5",
        "stock 0 0 0 base:iron 1",
        "node 0 0 0 0 0 0 5 5",
        "route 0 0 0 0 0 0 1 0 0 2",
        "clear 0 0 0",
    ];
    cmd_all(&mut w, 20, &locked, false);
    cmd_all(&mut w, 30, &["pause 0 0 0", "resume 0 0 0"], true);
    w.advance(1_000).unwrap();
    let snap = view(&w);
    // 1ms 直达线被跳过，物品 1 走两段 7+9=16ms；物品 2 第二段余量 2 < 4，判为受阻。
    let path = vec![[0, 0, 0], [5, 0, 0], [10, 0, 0]];
    assert_eq!(snap[&BlockPos::new(0, 0, 0)].route, ready(path, 16));
    assert_eq!(snap[&BlockPos::new(2, 0, 0)].route, Route::Blocked);
    let mut d = bound_desk(1, [0, 0, 0], [10, 0, 0], 4);
    let mut s = Lanes::default();
    s.refresh(0, 1, [lane([0, 0, 0], [10, 0, 0], 8)]);
    assert!(d.observe(Some(3), &mut s, |_| 6));
    assert!(matches!(d.view().route, Route::Ready { travel_ms: 8, .. }));
    assert!(d.observe(None, &mut s, |_| 6));
    assert_eq!(d.view().route, Route::Unreachable);
    assert_eq!(d.view().alerts["base:iron"].stock, None);
}

fn edit_all(d: &mut Desk, lines: &[&str]) {
    for line in lines {
        let xs: Vec<&str> = line.split_whitespace().collect();
        d.edit(xs[0], &xs[1..]).unwrap();
    }
}
#[test]
fn desk_codec_roundtrip_and_invalid_payload_rejection() {
    let mut unbound = Desk::place(&["9", "44"]).unwrap();
    let cmds = "watch base:coal 12;stock base:coal 3;watch base:stone 8;node 0 0 0 4 6;node 1 0 0 7 6;route 0 0 0 1 0 0 4;pause";
    edit_all(&mut unbound, &cmds.split(';').collect::<Vec<_>>());
    let raw = unbound.encode();
    let decoded = Desk::decode(&raw).unwrap();
    assert_eq!(
        (unbound.view(), raw.clone()),
        (decoded.view(), decoded.encode())
    );
    let mut bound = bound_desk(5, [0, 0, 0], [2, 0, 0], 3);
    let mut s = Lanes::default();
    for (rev, room, want) in [
        (1, 5, ready(vec![[0, 0, 0], [2, 0, 0]], 11)),
        (2, 1, Route::Blocked),
    ] {
        s.refresh(rev * 1_000, rev, [lane([0, 0, 0], [2, 0, 0], 11)]);
        bound.observe(Some(2), &mut s, |_| room);
        let b_raw = bound.encode();
        let b_dec = Desk::decode(&b_raw).unwrap();
        assert_eq!(
            (b_dec.view().route, b_dec.binding().unwrap().item),
            (want, 5)
        );
        assert_eq!(b_raw, b_dec.encode());
    }
    assert!(Desk::decode(&[]).is_err());
    assert!((1..raw.len()).all(|n| Desk::decode(&raw[..n]).is_err()));
    for extra in [0u8, 2u8] {
        let mut bad = raw.clone();
        bad.push(extra);
        assert!(Desk::decode(&bad).is_err());
    }
    let (mut w3, mut w4, mut w5, mut w6) = (hdr(0, 1), hdr(0, 0), hdr(0, 0), hdr(0, 0));
    w3.str("");
    w4.u32(0).u8(2);
    w5.u32(0).u8(1).coords([0, 0, 0]).coords([1, 0, 0]).u32(0);
    w6.u32(1).coords([0, 0, 0]).u32(0).u32(4).u8(0);
    assert!(Desk::decode(&hdr(2, 0).finish()).is_err());
    assert!(Desk::decode(&hdr(0, MAX_RULES_PER_BASE as u32 + 1).finish()).is_err());
    for b in [w3.finish(), w4.finish(), w5.finish(), w6.finish()] {
        assert!(Desk::decode(&b).is_err());
    }
}

#[test]
fn step_size_independent_determinism_and_save_reload() {
    let raw = "place 0 0 0 1 7;watch 0 0 0 base:coal 20;stock 0 0 0 base:coal 5;watch 0 0 0 base:stone 12;stock 0 0 0 base:stone 4;node 0 0 0 0 0 0 3 5;node 0 0 0 1 0 0 6 5;route 0 0 0 0 0 0 1 0 0 4";
    let setup: Vec<&str> = raw.split(';').collect();
    let run = |tick_ms: u32, steps: &[u64]| -> World {
        let mut w = world(tick_ms);
        cmd_all(&mut w, 1, &setup, true);
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        w
    };
    let (a, b, c) = (
        run(1, &[125_000]),
        run(50, &[333, 999, 59_001, 60_000, 4_667]),
        run(1_000, &[1_000, 29_000, 30_000, 65_000]),
    );
    for o in [&b, &c] {
        assert_eq!((view(&a), a.digest()), (view(o), o.digest()));
        assert_eq!(a.revision(AUTOMATION_ID), o.revision(AUTOMATION_ID));
    }
    let (mut store, mut saved, mut loaded) = (MemoryStore::default(), run(50, &[30_000]), world(1));
    saved.save(&mut store).unwrap();
    loaded.load(&mut store).unwrap();
    saved.advance(95_000).unwrap();
    [17, 1_983, 60_000, 33_000].into_iter().for_each(|dt| {
        loaded.advance(dt).unwrap();
    });
    assert_eq!(
        (view(&saved), saved.digest()),
        (view(&loaded), loaded.digest())
    );
}

#[test]
fn far_64bit_coord_isolation_and_boundary_safety() {
    let mut w = world(50);
    let (pa, pb) = (BlockPos::new(FAR, 0, -FAR), BlockPos::new(-FAR, 64, FAR));
    let (a, b) = (format!("{FAR} 0 -{FAR}"), format!("-{FAR} 64 {FAR}"));
    let cmds = [
        format!("place {a} 1 7"),
        format!("watch {a} base:coal 10"),
        format!("stock {a} base:coal 2"),
        format!("node {a} 0 0 0 5 4"),
        format!("node {a} 1 0 0 6 4"),
        format!("route {a} 0 0 0 1 0 0 3"),
        format!("place {b} 2 9"),
        format!("watch {b} base:stone 10"),
        format!("stock {b} base:stone 9"),
        format!("pause {b}"),
    ];
    let refs: Vec<&str> = cmds.iter().map(String::as_str).collect();
    cmd_all(&mut w, 1, &refs, true);
    w.advance(1_000).unwrap();
    let snap = view(&w);
    assert_eq!(snap[&pa].alerts["base:coal"].delivered, 1);
    assert_eq!(snap[&pb].alerts["base:stone"].delivered, 0);
    assert!(snap[&pb].paused && snap[&pb].route == Route::None);
    let (hi, max) = (Coord::MAX - 1, Coord::MAX);
    let mut edge = Desk::place(&["1", "1"]).unwrap();
    let el = [
        format!("node {hi} 0 0 5 4"),
        format!("node {max} 0 0 7 4"),
        format!("route {hi} 0 0 {max} 0 0 4"),
    ];
    edit_all(
        &mut edge,
        &el.iter().map(String::as_str).collect::<Vec<_>>(),
    );
    let want = ready(vec![[hi, 0, 0], [max, 0, 0]], 12);
    assert_eq!(edge.view().route, want);
    assert_eq!(Desk::decode(&edge.encode()).unwrap().view().route, want);
    let (from, to) = ([FAR, 0, -FAR], [FAR + 10, 0, -FAR]);
    let mut far_desk = bound_desk(9, from, to, 2);
    let mut s = Lanes::default();
    s.refresh(0, 1, [lane(from, to, 13)]);
    assert!(far_desk.observe(Some(1), &mut s, |_| 5));
    assert_eq!(far_desk.view().route, ready(vec![from, to], 13));
}
