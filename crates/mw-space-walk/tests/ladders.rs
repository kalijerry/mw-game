//! 在载具和环面上走路也认方块的实际外形：贴着的梯子能爬，整机空着的格子能穿过，薄台面能站。
use glam::Vec3;
use mw_motion::{Pose, Quat};
use mw_physics::FrameSample;
use mw_player::{MoveInput, Player, PlayerConfig};
use mw_ring::RingShape;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::{SpaceKey, Spaces, Wrap};
use mw_space_walk::{step_cabin_player, Nearby, Rider, SpaceView};
use mw_world::body::{fill_name, Body};
use mw_world::hull::{Hull, HullCell};
use mw_world::state::Aabb;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Registry};
use std::collections::BTreeMap;

const DT: f32 = 1.0 / 60.0;
/// 台面顶高，格。
const DECK: f64 = 2.5;
const NORTH: MoveInput = MoveInput {
    forward: 1.0,
    right: 0.0,
    jump: false,
    sneak: false,
    sprint: false,
};

/// 一台小机器：主格这一列南面贴着梯子，往北伸出一片薄台面，台面底下两格是空的。
fn registry() -> Registry {
    let mut reg = Registry::new();
    reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let ladder = |top| Aabb::new([4, 0, 29], [28, top, 32]);
    let plate = |z1| Aabb::new([0, 13, 0], [32, 16, z1]);
    let cell = |solid: &[Aabb], climb: &[Aabb]| HullCell {
        solid: solid.to_vec(),
        climb: climb.to_vec(),
        moving: Vec::new(),
    };
    let rung = |top, z1: Option<u8>| {
        let mut solid = vec![ladder(top)];
        solid.extend(z1.map(plate));
        cell(&solid, &[ladder(top)])
    };
    let hull = BTreeMap::from([
        ([0, 0, 0], rung(32, None)),
        ([0, 1, 0], rung(32, None)),
        ([0, 2, 0], rung(16, Some(29))),
        ([0, 2, -1], cell(&[plate(32)], &[])),
    ]);
    let def = BlockDef {
        hull: Some(Hull::new(hull)),
        ..BlockDef::solid("base:tower", 2)
    };
    let cells = [[0, 1, 0], [0, 2, 0], [0, 0, -1], [0, 1, -1], [0, 2, -1]];
    reg.register_body(def, &cells).unwrap();
    reg
}

/// 石头地面上放一台机器，主格在 (10, 0, 10)。
fn yard(reg: &Registry, wrap: Option<Wrap>) -> (Spaces, SpaceKey) {
    let mut spaces = Spaces::new();
    let key = spaces.create(wrap);
    let space = spaces.get_mut(key).unwrap();
    let stone = reg.lookup("base:stone").unwrap();
    for x in 2..18 {
        for z in 2..18 {
            space.set(BlockPos::new(x, -1, z), stone);
        }
    }
    let home = BlockPos::new(10, 0, 10);
    let tower = reg.lookup("base:tower").unwrap();
    space.set(home, tower);
    let Some(Body::Home(cells)) = reg.body(tower) else {
        panic!("不是整机");
    };
    for c in cells.iter() {
        let fill = reg.lookup(&fill_name(c.link)).unwrap();
        space.set(home.offset(c.at), fill);
    }
    (spaces, key)
}

/// 让 `step` 推着人走 `seconds` 秒，返回停在哪。
fn walk(from: Vec3, yaw: f32, seconds: f32, mut step: impl FnMut(&mut Player)) -> glam::DVec3 {
    let mut player = Player::new(from, PlayerConfig::default());
    player.look.yaw = yaw;
    for _ in 0..(seconds / DT) as u32 {
        step(&mut player);
    }
    player.body.pos
}

/// 从地面顶着梯子走上台面，再从台面底下横着穿过去。
fn check(mut step: impl FnMut(&mut Player)) {
    let mut top: f64 = 0.0;
    walk(Vec3::new(10.5, 0.0, 12.0), 0.0, 2.5, |p| {
        step(p);
        let on = p.body.on_ground && p.body.pos.z < 10.5;
        top = if on { p.body.pos.y } else { top };
    });
    assert!((top - DECK).abs() < 0.02, "没站上台面，最高站在 {top}");
    let west = -std::f32::consts::FRAC_PI_2;
    let out = walk(Vec3::new(12.0, 0.0, 9.5), west, 1.5, &mut step);
    assert!(out.x < 9.5 && out.y.abs() < 0.02, "台面底下被挡在 {out}");
}

#[test]
fn a_machine_on_a_vehicle_is_climbed_and_walked_under() {
    let reg = registry();
    let (spaces, key) = yard(&reg, None);
    let view = SpaceView::new(spaces.get(key).unwrap(), &reg, Grid::Straight, Vec3::NEG_Y);
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -20.0, 0.0],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let mut accum = 0.0;
    check(|p| {
        step_cabin_player(p, &view, &sample, &NORTH, &mut accum, DT);
    });
}

#[test]
fn a_machine_on_a_spinning_ring_is_climbed_and_walked_under() {
    let reg = registry();
    let shape = RingShape::legacy();
    let wrap = Wrap::new(480, 80);
    let (spaces, key) = yard(&reg, wrap);
    // 内甲板上约一倍重力。
    let spin = (20.0 / shape.inner_deck_radius()).sqrt();
    let placed = |angle| Placed {
        grid: Grid::Ring(shape),
        pose: Pose {
            at: [0.0, 200.0, 0.0],
            turn: Quat::about([0.0, 0.0, 1.0], angle),
            velocity: [0.0; 3],
            spin: [0.0, 0.0, spin],
        },
    };
    let sample = FrameSample {
        time_ms: 0,
        origin: [0.0, 200.0, 0.0],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0; 3],
        spin_local: [0.0, 0.0, spin],
        spin_accel_local: [0.0; 3],
    };
    let near = |angle| Nearby {
        key,
        space: spaces.get(key).unwrap(),
        placed: placed(angle),
        hold: Hold::Field {
            enter: 12.0,
            leave: 16.0,
        },
        priority: 0,
    };
    let mut rider = Rider::inside(key, placed(0.0));
    let mut angle = 0.0;
    check(|p| {
        angle += spin * f64::from(DT);
        rider.step_ring_physics(p, &near(angle), &sample, &NORTH, &reg, DT);
    });
}
