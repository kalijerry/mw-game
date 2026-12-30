//! 反应堆模组层清单校验、限幅与停电暂停联动、编解码拒错、步长无关确定性与 64 位远坐标隔离测试。

use mw_mod_reactor::{ReactorModule, ReactorSnapshot, Status, MANIFEST, REACTOR_ID};
use mw_reactor::{enriched as e, fission as f, fusion as u};
use mw_runtime::{
    BlockPos, Coord, MemoryStore, ModuleSet, RawCmd, StateStore, World, WorldConfig, Writer,
};

const DOMAIN_KEY: &str = "base-reactor";

fn world(threads: usize) -> World {
    let cfg = WorldConfig {
        threads,
        ..WorldConfig::default()
    };
    ModuleSet::new().add(ReactorModule).build(cfg).unwrap()
}
fn cmd(w: &World, op: u64, payload: &str) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        target: REACTOR_ID.into(),
        payload: payload.as_bytes().to_vec(),
        expected_revision: w.revision(REACTOR_ID).unwrap(),
    }
}
fn view(w: &World) -> &ReactorSnapshot {
    w.snapshot::<ReactorSnapshot>().unwrap().1
}
fn run_ops(w: &mut World, next_op: &mut u64, ops: &[&str]) {
    for op in ops {
        let c = cmd(w, *next_op, op);
        *next_op += 1;
        let first = w.submit(c.clone()).unwrap();
        assert_eq!(w.submit(c).unwrap(), first);
    }
}

#[test]
fn manifest_and_command_validation() {
    assert_eq!(MANIFEST.id, "reactor");
    assert_eq!(MANIFEST.domains, &[REACTOR_ID]);
    assert_eq!(MANIFEST.namespaces, &["reactor"]);
    assert!(MANIFEST.deps.is_empty() && MANIFEST.conflicts.is_empty());

    let (mut w, mut op) = (world(1), 0);
    for payload in [
        "place 0 0 0",
        "place 0 0 0 unknown",
        "place 0 0 0 fission ..R",
        "place 0 0 0 fission .........................X",
        "place 0 0 0 fission ........................X",
        "place 0 0 0 enriched 0 off",
        "place 0 0 0 enriched 99 off",
        "place 0 0 0 enriched 1 maybe",
        "place 0 0 0 fusion 4",
        "place 0 0 0 fusion 8",
    ] {
        assert!(w.submit(cmd(&w, op, payload)).is_err(), "应拒收：{payload}");
        op += 1;
    }

    let place_board = format!("place 0 0 0 fission {}", "RSM......................");
    run_ops(
        &mut w,
        &mut op,
        &[
            &place_board,
            "place 1 0 0 enriched 1 on",
            "place 2 0 0 fusion 5",
        ],
    );
    assert_eq!(view(&w).len(), 3);
    for payload in [
        "rod 0 0 0 5 0",
        "rod 0 0 0 0 5",
        "rod 0 0 0 0 0",
        "spent 0 0 0 1 0",
        "stop 0 0 0 maybe",
        "supply 0 0 0 1 1 0 1",
        "feed 1 0 0 10 10",
        "rod 2 0 0 2 2",
        "power 1 0 0 100",
    ] {
        assert!(w.submit(cmd(&w, op, payload)).is_err(), "应拒收：{payload}");
        op += 1;
    }

    let max_sup = format!("supply 1 0 0 {} 0 0 0", u64::MAX);
    let max_feed = format!("feed 2 0 0 {} 0", u64::MAX);
    run_ops(&mut w, &mut op, &[&max_sup, &max_feed]);
    assert!(w.submit(cmd(&w, op, "supply 1 0 0 1 0 0 0")).is_err());
    assert!(w.submit(cmd(&w, op + 1, "feed 2 0 0 1 0")).is_err());
}

#[test]
fn enriched_booster_and_limit_boundaries() {
    let (mut w, mut op) = (world(1), 0);
    let pos = BlockPos::new(0, 0, 0);
    run_ops(
        &mut w,
        &mut op,
        &[
            "place 0 0 0 enriched 1 on",
            "supply 0 0 0 100000 100000 100000 0",
            "load 0 0 0 500 5000",
        ],
    );
    w.advance(1000).unwrap();
    assert!(matches!(
        view(&w)[&pos].status,
        Status::Enriched(_, e::Limit::WasteFull)
    ));
    assert_eq!(view(&w)[&pos].energy_mu, 0);

    // 腾出废液空间后提高需求，命中端口上限。
    let over_cap = format!("load 0 0 0 {} 100000", e::OUTPUT_CAP + 500);
    run_ops(&mut w, &mut op, &["supply 0 0 0 0 0 0 100000", &over_cap]);
    w.advance(1000).unwrap();
    assert!(matches!(
        view(&w)[&pos].status,
        Status::Enriched(_, e::Limit::PortCap)
    ));
    assert_eq!(view(&w)[&pos].energy_mu, e::OUTPUT_CAP * 1000);

    // 缺少增益液时触发 NoFuel，补足后恢复供电并保持整数守恒。
    let pos_nf = BlockPos::new(1, 0, 0);
    run_ops(
        &mut w,
        &mut op,
        &[
            "place 1 0 0 enriched 1 on",
            "supply 1 0 0 10000 10000 0 10000",
            "load 1 0 0 100 1000",
        ],
    );
    w.advance(1000).unwrap();
    assert!(matches!(
        view(&w)[&pos_nf].status,
        Status::Enriched(_, e::Limit::NoFuel)
    ));
    assert_eq!(view(&w)[&pos_nf].energy_mu, 0);

    run_ops(&mut w, &mut op, &["supply 1 0 0 0 0 1000 0"]);
    w.advance(1000).unwrap();
    let Status::Enriched(tanks, e::Limit::None) = &view(&w)[&pos_nf].status else {
        panic!("补充增益液后应恢复运行");
    };
    assert_eq!(view(&w)[&pos_nf].energy_mu, 100_000);
    assert_eq!(tanks.fuel_ul, tanks.waste_room_ul);
    assert!(tanks.booster_ul < 1000);
}

#[test]
fn fusion_ring_charge_pause_recovery_and_turbine() {
    let (mut w, mut op) = (world(1), 0);
    let pos = BlockPos::new(0, 0, 0);
    let ring = |w: &World| match view(w)[&pos].status {
        Status::Ring(s, b, f, p) => (s, b, f, p, view(w)[&pos].energy_mu),
        _ => panic!("期望环形机组视图"),
    };
    run_ops(
        &mut w,
        &mut op,
        &[
            "place 0 0 0 fusion 5",
            "feed 0 0 0 30 30",
            "power 0 0 0 4860",
        ],
    );

    w.advance(100_000).unwrap();
    let (s, buf, feed, produced, energy) = ring(&w);
    assert_eq!(s, u::RingState::Charging);
    assert!(buf < u::RINGS[0].start_mu);
    assert_eq!((feed, produced, energy), ([30, 30], 0, 0));

    w.advance(316_000).unwrap();
    let (s, _, feed, produced_run, energy_run) = ring(&w);
    assert_eq!(s, u::RingState::Running);
    assert!(produced_run >= 20 && feed[0] == feed[1]);

    run_ops(&mut w, &mut op, &["power 0 0 0 0"]);
    w.advance(120_000).unwrap();
    let (s, _, _, produced_pause, _) = ring(&w);
    assert_eq!(s, u::RingState::Paused);
    assert!(produced_pause >= produced_run);

    run_ops(&mut w, &mut op, &["power 0 0 0 4860"]);
    w.advance(20_000).unwrap();
    let (s, _, _, produced_resumed, energy_resumed) = ring(&w);
    assert_eq!(s, u::RingState::Running);
    assert!(produced_resumed >= produced_pause && energy_resumed >= energy_run);
}

#[test]
fn save_codec_rejects_corrupt_truncated_and_invalid_payloads() {
    let (mut w, mut op) = (world(1), 0);
    run_ops(
        &mut w,
        &mut op,
        &[
            "place 0 0 0 fission",
            "rod 0 0 0 2 2",
            "place 1 0 0 enriched 1 on",
            "supply 1 0 0 5000 5000 5000 5000",
            "load 1 0 0 100 1000",
            "place 2 0 0 fusion 5",
            "feed 2 0 0 20 20",
            "power 2 0 0 4860",
        ],
    );
    w.advance(1500).unwrap();

    let mut save = MemoryStore::default();
    w.save(&mut save).unwrap();
    let valid_bytes = save.read_state(DOMAIN_KEY).unwrap().unwrap();

    let mut ok = world(2);
    ok.load(&mut save).unwrap();
    assert_eq!(view(&w), view(&ok));

    let mut extra = valid_bytes.clone();
    extra.push(0xAA);
    let mut flipped = valid_bytes.clone();
    let mid = flipped.len() / 2;
    flipped[mid] ^= 0xFF;
    let future = Writer::new().u32(99).bytes(&[]).finish();

    for blob in [
        vec![],
        valid_bytes[..valid_bytes.len() / 2].to_vec(),
        valid_bytes[..valid_bytes.len() - 1].to_vec(),
        extra,
        flipped,
        future,
    ] {
        let mut tampered = save.clone();
        tampered.write_state(DOMAIN_KEY, &blob).unwrap();
        assert!(world(1).load(&mut tampered).is_err(), "损坏存档必须拒收");
    }

    let core_bytes = f::Core::new(f::Layout::default()).encode();
    let enriched_bytes = e::Reactor::new(0, true).encode();
    let mut core_extra = core_bytes.clone();
    core_extra.push(1);
    let mut enriched_extra = enriched_bytes.clone();
    enriched_extra.push(1);
    assert!(f::Core::decode(&core_bytes[..core_bytes.len() - 1]).is_err());
    assert!(f::Core::decode(&core_extra).is_err());
    assert!(e::Reactor::decode(&enriched_bytes[..enriched_bytes.len() - 1]).is_err());
    assert!(e::Reactor::decode(&enriched_extra).is_err());
}

#[test]
fn step_size_determinism_and_far_coord_isolation() {
    let (near_x, far_x, far_y, far_z): (Coord, Coord, Coord, Coord) =
        (0, 1_000_000_000_000, 64, -1_000_000_000_000);
    let (near_pos, far_pos) = (
        BlockPos::new(near_x, 0, 0),
        BlockPos::new(far_x, far_y, far_z),
    );

    let init_ops = [
        format!("place {near_x} 0 0 enriched 1 on"),
        format!("supply {near_x} 0 0 10000 10000 10000 10000"),
        format!("load {near_x} 0 0 120 2000"),
        format!("place {far_x} {far_y} {far_z} enriched 1 on"),
        format!("supply {far_x} {far_y} {far_z} 10000 10000 10000 10000"),
        format!("load {far_x} {far_y} {far_z} 120 2000"),
    ];
    let ops_ref: Vec<&str> = init_ops.iter().map(String::as_str).collect();

    let (mut w_single, mut w_split) = (world(1), world(4));
    let (mut op_a, mut op_b) = (0, 0);
    run_ops(&mut w_single, &mut op_a, &ops_ref);
    run_ops(&mut w_split, &mut op_b, &ops_ref);

    w_single.advance(3_457).unwrap();
    for dt in [1, 13, 199, 997, 1000, 1247] {
        w_split.advance(dt).unwrap();
    }
    assert_eq!(view(&w_single), view(&w_split));
    assert_eq!(w_single.digest(), w_split.digest());

    let near_before = view(&w_single)[&near_pos].clone();
    let stop_far = format!("load {far_x} {far_y} {far_z} 0 2000");
    run_ops(&mut w_single, &mut op_a, &[&stop_far]);
    assert_eq!(view(&w_single)[&near_pos], near_before);
    assert!(matches!(
        view(&w_single)[&far_pos].status,
        Status::Enriched(_, e::Limit::Demand)
    ));

    let far_stopped = view(&w_single)[&far_pos].energy_mu;
    w_single.advance(2000).unwrap();
    assert_eq!(view(&w_single)[&far_pos].energy_mu, far_stopped);
    assert!(view(&w_single)[&near_pos].energy_mu > near_before.energy_mu);
}
