//! 矿车沿轨道走：直线、弯道、上坡、尽头、加速、岔路与脱轨。期望位置按轨道摆法手推。

use glam::{DVec3, Vec3};
use mw_coord::{coord3, Coord};
use mw_physics::PhysicsRegistry;
use mw_player::testing::GridView;
use mw_player::{CellVec, Medium, VoxelView};
use mw_transport::{Cart, CartDrive, CartParams, Heading, Rail, RailView, Wagon, GRAVITY};
use std::collections::BTreeMap;

struct Track(BTreeMap<[Coord; 3], Rail>);

impl RailView for Track {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        self.0.get(&c.to_array()).copied()
    }
}

/// 轨道外全是实心：尽头顶着方块，车留在轨上。
impl VoxelView for Track {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Solid
    }
}

fn track(cells: &[[i32; 3]]) -> Track {
    Track(cells.iter().map(|&c| (coord3(c), Rail::Plain)).collect())
}

const PUSH: CartDrive = CartDrive {
    throttle: 1.0,
    turn: 0.0,
    flip: false,
};

fn run(cart: &mut Cart, rails: &Track, drive: CartDrive, secs: f32) {
    let mut wagon = Wagon::Railed(*cart);
    roll(&mut wagon, rails, rails, drive, secs, 0.05);
    let Wagon::Railed(c) = wagon else {
        panic!("不该脱轨：{wagon:?}");
    };
    *cart = c;
}

fn roll<W: VoxelView>(
    wagon: &mut Wagon,
    world: &W,
    rails: &Track,
    drive: CartDrive,
    secs: f32,
    dt: f32,
) {
    let (p, physics) = (CartParams::default(), PhysicsRegistry::with_defaults());
    for _ in 0..(secs / dt).round() as u32 {
        wagon.step(world, rails, &p, &physics, drive, dt);
    }
}

#[test]
fn follows_a_corner_and_stops_at_the_end() {
    // 向东两格后拐向南两格。
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 0, 0], [2, 0, 1], [2, 0, 2]]);
    let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 10.0);
    assert_eq!(cart.cell, CellVec::new(2, 0, 2));
    assert_eq!(cart.pos(), DVec3::new(2.5, 0.125, 3.0));
    assert_eq!(cart.speed, 0.0);
}

#[test]
fn climbs_one_block_steps() {
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 1, 0], [3, 1, 0]]);
    let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 10.0);
    assert_eq!(cart.cell, CellVec::new(3, 1, 0));
}

#[test]
fn booster_launches_and_coasting_stays_under_the_cap() {
    let mut cells = track(&(0..40).map(|x| [x, 0, 0]).collect::<Vec<_>>());
    for x in 0..6 {
        cells.0.insert([x, 0, 0], Rail::Booster);
    }
    let mut cart = Cart::new(&cells, CellVec::ZERO, Heading::East).unwrap();
    run(&mut cart, &cells, CartDrive::default(), 1.0);
    assert!(cart.speed > 8.0 && cart.speed <= 12.0, "{cart:?}");
}

#[test]
fn junction_takes_the_side_the_driver_asks_for() {
    let rails = track(&[[0, 0, 0], [1, 0, 0], [2, 0, 0], [1, 0, -1], [1, 0, 1]]);
    for (turn, end) in [(1.0, [1, 0, 1]), (-1.0, [1, 0, -1]), (0.0, [2, 0, 0])] {
        let mut cart = Cart::new(&rails, CellVec::ZERO, Heading::East).unwrap();
        run(&mut cart, &rails, CartDrive { turn, ..PUSH }, 5.0);
        assert_eq!(cart.cell.to_array(), end);
    }
}

#[test]
fn braking_stops_then_reverses() {
    let rails = track(&(0..20).map(|x| [x, 0, 0]).collect::<Vec<_>>());
    let mut cart = Cart::new(&rails, CellVec::new(10, 0, 0), Heading::East).unwrap();
    run(&mut cart, &rails, PUSH, 1.0);
    let brake = CartDrive {
        throttle: -1.0,
        ..Default::default()
    };
    run(&mut cart, &rails, brake, 2.0);
    let stopped = cart.pos().x;
    assert_eq!(cart.speed, 0.0);
    let flip = CartDrive {
        flip: true,
        ..Default::default()
    };
    run(&mut cart, &rails, flip, 0.05);
    run(&mut cart, &rails, PUSH, 2.0);
    assert!(cart.pos().x < stopped - 1.0, "{cart:?}");
}

/// 平地上空八格高的一段直轨，向东跑到头，尽头外面是空的。
fn high_line() -> (GridView, Track) {
    (GridView::flat(), track(&[[0, 8, 0], [1, 8, 0], [2, 8, 0]]))
}

fn racing(rails: &Track, speed: f32) -> Wagon {
    let mut cart = Cart::new(rails, CellVec::new(0, 8, 0), Heading::East).unwrap();
    cart.speed = speed;
    Wagon::Railed(cart)
}

#[test]
fn a_fast_cart_flies_off_the_end_on_a_parabola_whether_ridden_or_empty() {
    let (world, rails) = high_line();
    let mut spots = Vec::new();
    for (drive, dt) in [
        (CartDrive::default(), 1.0 / 60.0),
        (CartDrive::default(), 0.05),
        (PUSH, 1.0 / 60.0),
    ] {
        let mut wagon = racing(&rails, 10.0);
        let mut t = 0.0;
        while matches!(wagon, Wagon::Railed(_)) {
            roll(&mut wagon, &world, &rails, drive, dt, dt);
        }
        let (from, v) = (wagon.pos(), wagon.vel());
        // 到头时约 √(100 − 2·0.3·2.5) = 9.92，卡口再吃掉 4²：√(98.5 − 16) = 9.08。
        assert!((v.x - 9.08).abs() < 0.05, "{v}");
        while wagon.pos().y > 1.0 {
            roll(&mut wagon, &world, &rails, drive, dt, dt);
            t += dt;
        }
        let fell = from.y - wagon.pos().y;
        let want = f64::from(-v.y * t + 0.5 * GRAVITY * t * t);
        assert!((fell - want).abs() < 0.02, "落了 {fell}，应为 {want}");
        assert!((wagon.pos().x - from.x - f64::from(v.x * t)).abs() < 0.02);
        roll(&mut wagon, &world, &rails, drive, 4.0, dt);
        assert_eq!(wagon.vel(), Vec3::ZERO);
        spots.push(wagon.pos());
    }
    for at in &spots {
        assert!(at.distance(spots[0]) < 0.2, "{spots:?}");
    }
}

#[test]
fn a_pushed_cart_stays_at_the_end_and_a_removed_rail_lets_go() {
    let (world, mut rails) = high_line();
    let mut wagon = racing(&rails, 0.0);
    roll(&mut wagon, &world, &rails, PUSH, 5.0, 0.05);
    assert_eq!(wagon.pos(), DVec3::new(3.0, 8.125, 0.5));
    // 按停下的位置重新认，还在轨上。
    assert!(matches!(
        Wagon::at(&rails, wagon.pos(), wagon.yaw()),
        Wagon::Railed(c) if c.t == 1.0
    ));
    rails.0.clear();
    roll(&mut wagon, &world, &rails, CartDrive::default(), 0.5, 0.05);
    let fell = 8.125 - wagon.pos().y;
    assert!((fell - 2.5).abs() < 0.05, "半秒落 g/8 = 2.5 格：{fell}");
}

#[test]
fn a_falling_cart_lands_back_on_a_rail_and_rolls_on() {
    let (world, mut rails) = high_line();
    for x in 3..60 {
        rails.0.insert(coord3([x, 0, 0]), Rail::Plain);
    }
    let mut wagon = racing(&rails, 10.0);
    roll(&mut wagon, &world, &rails, CartDrive::default(), 2.0, 0.05);
    assert!(matches!(wagon, Wagon::Railed(_)), "{wagon:?}");
    assert!((8.0..9.1).contains(&wagon.vel().x), "{:?}", wagon.vel());
}
