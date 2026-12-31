//! `mw-mod-drops` 模组层联动集成测试：批处理、键控存读、空间隔离、损坏载荷拒收、步长无关性与 64 位远坐标。

mod common;

use common::{dyed, items, plain, run, spawn};
use mw_mod_drops::{
    DropEnv, DropLocation, DropsDomain, DropsRead, DropsSnapshot, DropsStage, DropsSystem, Field,
    FrameSample, HostDrops, SimGate, SpaceResolver, DEFAULT_FRAME, DROPS_ID,
};
use mw_runtime::action::{Domain, Stage};
use mw_runtime::{coord, Coord, ModuleSet, RawCmd, System, World, WorldConfig};
use std::collections::BTreeSet;
use std::sync::Arc;

struct FloorField(Coord);
impl Field for FloorField {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] <= self.0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

struct TestResolver {
    outer_dim: Option<&'static str>,
    space1_floor: Coord,
}
impl SpaceResolver for TestResolver {
    fn resolve(&self, loc: &DropLocation, _now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        (loc.space == Some(1)).then(|| {
            let env = DropEnv::vacuum(FrameSample::stationary(0, [0.0, -9.8, 0.0]));
            (
                Arc::new(FloorField(self.space1_floor)) as Arc<dyn Field>,
                env,
            )
        })
    }
    fn world_dim(&self) -> Option<String> {
        self.outer_dim.map(str::to_owned)
    }
}

fn host_world(tick_ms: u32, gate: Option<SimGate>, resolver: Arc<TestResolver>) -> World {
    let mut host = HostDrops::new(true, None)
        .with_field(Arc::new(FloorField(0)))
        .with_space_resolver(resolver);
    if let Some(g) = gate {
        host = host.with_sim_gate(g);
    }
    let mut set = ModuleSet::new();
    set.add(host);
    let cfg = WorldConfig {
        seed: 17,
        tick_ms,
        threads: 1,
    };
    set.build(cfg).unwrap()
}

fn raw_cmd(world: &World, op: u64, payload: &[u8]) -> RawCmd {
    RawCmd {
        target: DROPS_ID.into(),
        player: 1,
        op,
        expected_revision: world.revision(DROPS_ID).unwrap(),
        payload: payload.to_vec(),
    }
}

fn snap(world: &World) -> &DropsSnapshot {
    world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1
}

#[test]
fn host_drops_batch_sim_gate_and_space_resolver_wiring() {
    let s1 = DropLocation::in_space("base:overworld", 1);
    let s2 = DropLocation::in_space("base:overworld", 2);
    let gate = SimGate::new();
    let active_chunks = Some(BTreeSet::from([[coord(0), coord(0), coord(0)]]));
    gate.set_active_all(active_chunks, Some(BTreeSet::from([s1.clone()])));
    let res = Arc::new(TestResolver {
        outer_dim: None,
        space1_floor: coord(6),
    });
    let mut w = host_world(50, Some(gate), res);
    let batch = concat!(
        "spawn_in 500 5000 500 0 0 0 1 2 0 base:overworld 0 base:world\n",
        "spawn_in 80500 5000 500 0 0 0 1 3 0 base:overworld 0 base:world\n",
        "spawn_in 500 10000 500 0 0 0 2 4 0 base:overworld 1 1 space:1\n",
        "spawn_in 500 10000 500 0 0 0 2 5 0 base:overworld 1 2 space:2"
    );
    w.submit(raw_cmd(&w, 1, batch.as_bytes())).unwrap();
    w.advance(1_500).unwrap();

    let s = snap(&w);
    let by_id = |id: u64| s.drops.iter().find(|d| d.id == id).unwrap();
    assert_eq!(s.drop_count, 4);
    assert!(by_id(0).pos[1] < 2.0, "主世界活跃块应落到 Y=0 地板");
    assert_eq!((by_id(1).pos[1], by_id(1).age), (5.0, 0.0));
    assert!(by_id(2).pos[1] > 6.5 && by_id(2).pos[1] < 8.5);
    assert_eq!((by_id(3).pos[1], by_id(3).age), (10.0, 0.0));
    assert_eq!((s.location_of(2), s.location_of(3)), (s1, s2));

    let mv = b"move_loc 3 2500 5000 500 0 0 0 base:overworld 0 base:world";
    w.submit(raw_cmd(&w, 2, mv)).unwrap();
    w.advance(1_500).unwrap();
    let s = snap(&w);
    let moved = s.drops.iter().find(|d| d.id == 3).unwrap();
    assert_eq!(s.location_of(3), DropLocation::overworld());
    assert!(moved.count == 5 && moved.pos[1] < 2.0);
}

#[test]
fn host_drops_custom_dim_normalizes_legacy_v4_save() {
    let mut legacy = DropsSystem::empty().with_items(items());
    run(&mut legacy, &spawn(dyed("stone", 5), 4, 300)).unwrap();
    assert_eq!(legacy.version(), 4);
    let v4 = legacy.save();
    let res = Arc::new(TestResolver {
        outer_dim: Some("base:orbit"),
        space1_floor: coord(0),
    });
    let back = DropsSystem::empty()
        .with_items(items())
        .with_space_resolver(res)
        .restore(4, &v4)
        .unwrap();
    let expected = DropLocation::with_frame("base:orbit", None, DEFAULT_FRAME);
    assert_eq!(back.location_of(0), expected);
    assert_eq!(back.get(0).unwrap().key, dyed("stone", 5));
    assert_eq!((back.get(0).unwrap().delay_ms, back.version()), (300, 5));
}

fn encode_stage(count: u32, piles: u32, scatter: u8) -> Vec<u8> {
    let mut b = vec![2u8];
    b.extend(1u32.to_le_bytes());
    b.extend([0.5_f64, 2.0, 0.5].iter().flat_map(|v| v.to_le_bytes()));
    b.extend([0u8; 12]);
    b.extend(5u16.to_le_bytes());
    b.extend(b"stone");
    b.extend([0u8; 4]);
    b.extend(count.to_le_bytes());
    b.extend([0u8; 4]);
    b.push(scatter);
    b.extend(piles.to_le_bytes());
    b.extend([0u8; 4]);
    b
}

#[test]
fn codec_and_command_as_reject_corrupted_truncated_and_illegal_payloads() {
    let mut bads = vec![
        vec![1u8],
        vec![0xFFu8],
        encode_stage(4, 1, 2),
        encode_stage(0, 1, 0),
        encode_stage(4, 0, 0),
        encode_stage(2, 3, 0),
    ];
    let mut nan_stage = encode_stage(2, 1, 0);
    nan_stage[5..13].copy_from_slice(&f64::NAN.to_le_bytes());
    bads.push(nan_stage);
    let mut dup = vec![2u8, 0, 0, 0, 0, 2, 0, 0, 0];
    for _ in 0..2 {
        dup.extend(7u64.to_le_bytes());
        dup.extend(1u32.to_le_bytes());
    }
    bads.push(dup);
    for b in &bads {
        assert!(DropsStage::decode(b).is_err());
    }

    let mut s = DropsSystem::empty().with_items(items());
    let loc = DropLocation::in_space("base:overworld", 3);
    s.spawn_in(loc, [1.0, 2.0, 3.0], [0.0; 3], 0, 5, 0.0)
        .unwrap();
    let v5 = s.save();
    assert!(s.restore(5, &v5).is_ok());
    let (mut zero_stk, mut bad_dirty, mut extra) = (v5.clone(), v5.clone(), v5.clone());
    // ground_y == 0 按 zigzag varint 占 1 字节：max_stack 在 9..13，dirty 在 29..33。
    zero_stk[9..13].copy_from_slice(&0u32.to_le_bytes());
    bad_dirty[29..33].copy_from_slice(&2u32.to_le_bytes());
    extra.push(0xAA);
    for b in [
        &zero_stk[..],
        &bad_dirty[..],
        &extra[..],
        &v5[..v5.len() / 2],
    ] {
        assert!(s.restore(5, b).is_err());
    }

    let mut inv = vec![0u8];
    inv.extend(500u64.to_le_bytes());
    inv.extend(500u64.to_le_bytes());
    for (p, raw) in [
        (1, &[0u8][..]),
        (0, &[0, 1, 2][..]),
        (0, &inv[..]),
        (1, b"spawn 0 2000 0 0 0 0 0 1 0\ncollect 0 1000 0 1"),
    ] {
        assert!(s.command_as(p, 500, raw).is_err());
    }
    assert_eq!(s.snapshot().drop_count, 1);
    assert!(DropsDomain::check(&s, &spawn(plain("stone"), 1, 0)).is_ok());
}

fn run_step_mode(tick_ms: u32, single_advance: bool) -> (u64, DropsSnapshot) {
    let res = Arc::new(TestResolver {
        outer_dim: None,
        space1_floor: coord(4),
    });
    let mut w = host_world(tick_ms, None, res);
    let batch = concat!(
        "spawn_in 500 5000 500 400 1200 0 1 6 0 base:overworld 0 base:world\n",
        "spawn_in 1500 9000 500 -200 500 0 2 8 100 base:overworld 1 1 space:1"
    );
    w.submit(raw_cmd(&w, 1, batch.as_bytes())).unwrap();
    if single_advance {
        w.advance(1_000).unwrap();
    } else {
        for _ in 0..(1_000 / u64::from(tick_ms)) {
            w.step().unwrap();
        }
    }
    (w.digest(), snap(&w).clone())
}

#[test]
fn step_size_independent_determinism_and_replay_parity() {
    let base = run_step_mode(50, false);
    assert_eq!(run_step_mode(50, true), base);
    assert_eq!(run_step_mode(100, false).1, base.1);
    assert_eq!(run_step_mode(200, false).1, base.1);

    let res = Arc::new(TestResolver {
        outer_dim: None,
        space1_floor: coord(4),
    });
    let (mut w_adv, mut w_rep) = (
        host_world(50, None, Arc::clone(&res)),
        host_world(50, None, res),
    );
    let cmd_b = b"spawn_in 500 5000 500 300 900 0 1 4 0 base:overworld 0 base:world";
    w_adv.submit(raw_cmd(&w_adv, 1, cmd_b)).unwrap();
    w_rep.submit(raw_cmd(&w_rep, 1, cmd_b)).unwrap();
    w_adv.advance(500).unwrap();
    DropsSystem::replay_physics_tick(&mut w_rep, 0, 500).unwrap();
    assert_eq!(w_rep.now_ms(), 0);
    assert_eq!(snap(&w_adv).drops[0].pos, snap(&w_rep).drops[0].pos);
    assert_eq!(snap(&w_adv).drops[0].vel, snap(&w_rep).drops[0].vel);
}

#[test]
fn far_coord_64bit_isolation_and_v5_roundtrip() {
    let base: i64 = if std::mem::size_of::<Coord>() > 4 {
        99_900_000_000
    } else {
        1_000_000_000
    };
    let pos_a = [base as f64 + 0.5, 5.0, 0.5];
    let pos_b = [-(base as f64) + 0.5, 5.0, 0.5];
    let chunk_a = [
        Coord::try_from(base.div_euclid(16)).unwrap(),
        coord(0),
        coord(0),
    ];
    let (s1, s2) = (
        DropLocation::in_space("base:overworld", 10),
        DropLocation::in_space("base:overworld", 20),
    );
    let mut s = DropsSystem::with_ground(Coord::try_from(base).unwrap(), 64)
        .unwrap()
        .with_items(items());
    let id_a = s.spawn_in(s1.clone(), pos_a, [0.0; 3], 0, 3, 0.0).unwrap();
    let id_b = s.spawn_in(s2.clone(), pos_b, [0.0; 3], 0, 5, 0.0).unwrap();

    let env = DropEnv::overworld(9.8, 30.0);
    s.step_in_chunks(&s1, 0.25, &env, &FloorField(0), &|_| 64, &|c| c == chunk_a);
    assert!(s.get(id_a).unwrap().pos[1] < 5.0 && s.get(id_b).unwrap().pos == pos_b);
    let near: Vec<u64> = s.near_in(&s1, pos_a, 2.0).iter().map(|d| d.id).collect();
    assert!(near == [id_a] && s.near_in(&s2, pos_a, 2.0).is_empty());
    assert_eq!(s.collect_in(&s2, pos_b, 0.05, &mut |_, _| 0), vec![(0, 5)]);
    assert!(s.get(id_b).is_none());

    let saved = s.save();
    let back = DropsSystem::empty()
        .with_items(items())
        .restore(s.version(), &saved)
        .unwrap();
    assert_eq!(back.save(), saved);
    assert_eq!(back.get(id_a).unwrap().pos[0], pos_a[0]);
    assert_eq!(back.location_of(id_a), s1);
}
