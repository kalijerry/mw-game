//! 模组层路标接线集成测试：分组/全局与视图联动、编解码往返与坏载荷拒收、步长确定性与远坐标隔离。

use mw_mod_waypoints::{
    format_share, parse_share, PlayerView, WaypointsModule, WaypointsSnapshot, BOOK_MAX,
    DEFAULT_DIM, HOME_MAX, MANIFEST, WAYPOINTS_ID,
};
use mw_runtime::{Coord, MemoryStore, ModuleSet, RawCmd, World, WorldConfig, Writer};

fn build_world(seed: u64) -> World {
    let mut set = ModuleSet::new();
    set.add(WaypointsModule);
    set.build(WorldConfig {
        seed,
        ..Default::default()
    })
    .unwrap()
}

fn submit_bytes(w: &mut World, player: u64, payload: Vec<u8>) -> Result<Vec<u8>, String> {
    let rev = w.revision(WAYPOINTS_ID).unwrap();
    let op = rev + 1;
    let cmd = RawCmd {
        target: WAYPOINTS_ID.into(),
        player,
        op,
        expected_revision: rev,
        payload,
    };
    w.submit(cmd)
        .map(|r| r.output)
        .map_err(|e| format!("{e:?}"))
}

fn run(w: &mut World, p: u64, s: &str) -> Result<Vec<u8>, String> {
    submit_bytes(w, p, s.as_bytes().to_vec())
}

fn snap(w: &World) -> &WaypointsSnapshot {
    w.snapshot::<WaypointsSnapshot>().unwrap().1
}

fn id_of(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn one_book(flags: u8, color: u8, icon: u32, sel: u32, extra_group: Option<u32>) -> Vec<u8> {
    let mut w = Writer::new();
    w.u32(1).u64(1).u32(1).u32(sel).u32(1);
    w.u32(1).str("p").coords([0, 64, 0]).u8(flags);
    w.str(DEFAULT_DIM).u8(color).u32(icon).u32(0);
    if let Some(target_id) = extra_group {
        for b in *b"WPG1" {
            w.u8(b);
        }
        w.u32(1).u64(1).u32(target_id).str("组");
    }
    w.finish()
}

#[test]
fn manifest_and_module_wire_groups_global_and_view_linkage() {
    assert_eq!(
        (MANIFEST.id, MANIFEST.domains),
        ("waypoints", [WAYPOINTS_ID].as_slice())
    );
    assert_eq!(MANIFEST.namespaces, &["waypoints"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let mut w = build_world(11);
    let vein = id_of(run(&mut w, 10, "add 12 64 -8 铁脉").unwrap());
    let gate = id_of(run(&mut w, 10, "@base:nether add -4 70 9 要塞").unwrap());
    for c in [
        format!("group {vein} 矿脉"),
        format!("global {vein} 0"),
        format!("team {vein} 1"),
        format!("beam {vein} 1"),
        format!("select {vein}"),
        format!("@base:nether group {gate} 传送"),
        "@base:nether color_name 2 要塞".into(),
        "@base:nether enable_name 0 要塞".into(),
        format!("@base:nether team {gate} 1"),
        "home 1 65 2".into(),
    ] {
        run(&mut w, 10, &c).unwrap();
    }
    let mate = id_of(run(&mut w, 20, "add 30 64 40 营地").unwrap());
    run(&mut w, 20, &format!("team {mate} 1")).unwrap();
    run(&mut w, 20, &format!("group {mate} 补给")).unwrap();

    let team: Vec<_> = snap(&w)
        .team_entries(&[20, 10], DEFAULT_DIM)
        .into_iter()
        .map(|(p, e)| (p, e.wp.name.clone(), e.meta.group.clone()))
        .collect();
    assert_eq!(
        team,
        [
            (10, "铁脉".into(), "矿脉".into()),
            (20, "营地".into(), "补给".into())
        ]
    );
    assert!(snap(&w).team_entries(&[10], "base:nether").is_empty());

    let extracted = snap(&w).extract(10, 1, |d| d.replace(':', "-")).save();
    let mut v = PlayerView::new(1, "base-overworld", true);
    v.adopt_remote(&extracted).unwrap();
    assert!(v.is_remote() && v.take_outbox().is_empty());
    assert_eq!(v.home, Some([1, 65, 2]));
    assert_eq!(v.dims(), ["base-nether", "base-overworld"]);
    assert_eq!(v.groups(), ["传送", "矿脉"]);
    assert_eq!((v.list().len(), v.all_marks().len()), (1, 2));

    v.set_connected(true);
    v.queue_death_history(true);
    v.queue_death_history(true);
    v.set_connected(true);
    v.set_connected(false);
    v.set_connected(true);
    v.queue_death_history(true);
    v.add_with("base-nether", "铜矿", [5, 60, -7], 4, false)
        .unwrap();
    v.set_group("铁脉", "-").unwrap();
    v.set_group_in("base-nether", "铜矿", "矿脉").unwrap();
    v.set_global("铁脉", true).unwrap();
    v.set_global_in("base-nether", "铜矿", false).unwrap();
    assert!(v.remove_in("base-nether", "要塞"));
    let expected = [
        "/waypoint death_history 1",
        "/waypoint death_history 1",
        "/waypoint @base-nether at 5 60 -7 铜矿",
        "/waypoint @base-nether color_name 4 铜矿",
        "/waypoint @base-nether enable_name 0 铜矿",
        "/waypoint group_name - 铁脉",
        "/waypoint @base-nether group_name 矿脉 铜矿",
        "/waypoint global_name 1 铁脉",
        "/waypoint @base-nether global_name 0 铜矿",
        "/waypoint @base-nether remove 要塞",
    ];
    assert_eq!(v.take_outbox(), expected);

    let first = snap(&w).find(10, DEFAULT_DIM, "铁脉").unwrap();
    let p = [first.wp.pos.0, first.wp.pos.1, first.wp.pos.2];
    let parsed =
        parse_share(&format_share(&first.meta.dim, p, &first.wp.name, &first.meta.group).unwrap())
            .unwrap();
    let [x, y, z] = parsed.pos;
    let id = id_of(
        run(
            &mut w,
            30,
            &format!("@{} add {x} {y} {z} {}", parsed.dim, parsed.name),
        )
        .unwrap(),
    );
    run(&mut w, 30, &format!("group {id} {}", parsed.group)).unwrap();
    let got = snap(&w).find(30, DEFAULT_DIM, "铁脉").unwrap();
    assert_eq!(
        (got.wp.pos, got.meta.group.as_str()),
        ((12, 64, -8), "矿脉")
    );
}

#[test]
fn store_round_trip_and_invalid_utf8_command_rejection() {
    let mut w = build_world(23);
    for (p, c) in [
        (1, "add 1 2 3 矿点"),
        (1, "group_name 深层 矿点"),
        (1, "global_name 0 矿点"),
        (1, "death_hist 4 64 5 1"),
        (1, "select 1"),
        (2, "@base:end add -9 80 7 祭坛"),
        (2, "@base:end home 10 81 11"),
    ] {
        run(&mut w, p, c).unwrap();
    }
    let before = w.digest();
    assert!(submit_bytes(&mut w, 1, vec![0xff, 0xfe]).is_err());
    assert_eq!(w.digest(), before);

    let saved = snap(&w).save();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut next = build_world(23);
    next.load(&mut store).unwrap();
    assert_eq!((next.digest(), snap(&next).save()), (before, saved.clone()));

    let mut view = PlayerView::new(1, DEFAULT_DIM, false);
    view.add("本地", [0, 64, 0]).unwrap();
    assert!(view.adopt_remote(&saved[..saved.len() - 1]).is_err());
    assert!(!view.is_remote() && view.marks().len() == 1 && view.take_outbox().is_empty());
}

#[test]
fn corrupt_truncated_and_illegal_wire_payloads_are_rejected() {
    let good = one_book(4, 7, 0, 0, Some(1));
    assert!(WaypointsSnapshot::open(Some(&good)).is_ok());
    assert!(WaypointsSnapshot::open(Some(&[])).is_err());
    for cut in [1, 4, good.len() / 2, good.len() - 3, good.len() - 1] {
        assert!(WaypointsSnapshot::open(Some(&good[..cut])).is_err());
    }
    let mut extra = good;
    extra.push(7);
    assert!(WaypointsSnapshot::open(Some(&extra)).is_err());

    for bad in [
        one_book(32, 7, 0, 0, None),
        one_book(4, 8, 0, 0, None),
        one_book(4, 7, u32::from(u16::MAX) + 1, 0, None),
        one_book(4, 7, 0, 9, None),
        one_book(4, 7, 0, 0, Some(99)),
    ] {
        assert!(WaypointsSnapshot::open(Some(&bad)).is_err());
    }

    let mut bad_order = Writer::new();
    bad_order.u32(2);
    for p in [2u64, 1] {
        bad_order.u64(p).u32(0).u32(0).u32(0);
    }
    let mut too_many = Writer::new();
    too_many.u32(1).u64(1).u32(0).u32(0);
    too_many.u32((BOOK_MAX + 1) as u32);
    let mut dup_home = Writer::new();
    dup_home.u32(0).u32(2);
    for _ in 0..2 {
        dup_home.u64(1).str(DEFAULT_DIM).coords([0, 64, 0]);
    }
    let mut max_homes = Writer::new();
    max_homes.u32(0).u32((HOME_MAX + 1) as u32);
    for i in 0..=HOME_MAX {
        max_homes.u64(1).str(&format!("d{i:02}")).coords([0, 64, 0]);
    }
    for mut w in [bad_order, too_many, dup_home, max_homes] {
        assert!(WaypointsSnapshot::open(Some(&w.finish())).is_err());
    }
}

#[test]
fn step_size_independent_determinism_and_far_coord_isolation() {
    let (fx, fz): (Coord, Coord) = (1 << 40, -(1 << 42));
    let cmds = [
        (1u64, "add 0 64 0 原点".to_owned()),
        (1, format!("add {fx} 72 {fz} 远矿")),
        (
            1,
            format!("@base:nether add {} 64 {} 边界", Coord::MAX, Coord::MIN),
        ),
        (1, "group 2 深矿".into()),
        (1, format!("death_hist {fx} 65 {fz} 1")),
        (1, format!("home {} 70 {}", Coord::MIN, Coord::MAX)),
        (2, "add -3 60 3 友点".into()),
        (2, "team 1 1".into()),
    ];
    let (mut coarse, mut fine) = (build_world(99), build_world(99));
    for (p, c) in &cmds {
        run(&mut coarse, *p, c).unwrap();
        run(&mut fine, *p, c).unwrap();
        coarse.advance(100).unwrap();
        for _ in 0..4 {
            fine.advance(25).unwrap();
        }
    }
    assert_eq!(coarse.now_ms(), fine.now_ms());
    assert_eq!(coarse.digest(), fine.digest());
    assert_eq!(snap(&coarse).save(), snap(&fine).save());

    let s = snap(&coarse);
    assert_eq!(s.find(1, DEFAULT_DIM, "原点").unwrap().wp.pos, (0, 64, 0));
    assert_eq!(s.find(1, DEFAULT_DIM, "远矿").unwrap().wp.pos, (fx, 72, fz));
    assert_eq!(
        s.find(1, "base:nether", "边界").unwrap().wp.pos,
        (Coord::MAX, 64, Coord::MIN)
    );
    assert_eq!(s.home(1, DEFAULT_DIM), Some((Coord::MIN, 70, Coord::MAX)));

    let mut view = PlayerView::new(1, DEFAULT_DIM, false);
    view.load(Some(&s.save())).unwrap();
    view.add_with("base:end", "极点", [Coord::MAX, 0, Coord::MIN], 5, true)
        .unwrap();
    let mut back = PlayerView::new(1, "base:end", false);
    back.load(Some(&view.take_save().unwrap())).unwrap();
    assert_eq!(back.find("极点").unwrap().pos, [Coord::MAX, 0, Coord::MIN]);
    assert!(back.find("远矿").is_none());

    let edge = format_share(DEFAULT_DIM, [30_000_000, 64, -30_000_000], "界", "").unwrap();
    assert!(parse_share(&edge).is_some());
    assert!(format_share(DEFAULT_DIM, [30_000_001, 64, 0], "越界", "").is_err());
    assert!(format_share(DEFAULT_DIM, [Coord::MAX, 64, Coord::MIN], "极远", "").is_err());
}
