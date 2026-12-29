//! 自动化铁轨（断电急刹、弯道自动连接、信号道岔）、碰撞冲击与功能矿车家族规则测试。

use mw_coord::{coord3, Coord};
use mw_physics::PhysicsRegistry;
use mw_player::testing::GridView;
use mw_player::{CellVec, Medium, VoxelView};
use mw_transport::{
    cart_container_slots, cart_kind_of_item, is_cart_item, is_cart_kind, is_rideable_cart, item_of,
    rail_connections, switch_exit, Cart, CartDrive, CartParams, Heading, Rail, RailView, Wagon,
    ALL_CART_KINDS, CART_CHEST_ITEM, CART_CHEST_KIND, CART_FURNACE_ITEM, CART_FURNACE_KIND,
    CART_HOPPER_ITEM, CART_HOPPER_KIND, CART_ITEM, CART_KIND, CART_TNT_ITEM, CART_TNT_KIND,
};
use std::collections::BTreeMap;

struct Track {
    cells: BTreeMap<[Coord; 3], Rail>,
    powered_switches: BTreeMap<[Coord; 3], bool>,
}

impl Track {
    fn new(list: &[([i32; 3], Rail)]) -> Self {
        Self {
            cells: list.iter().map(|&(p, r)| (coord3(p), r)).collect(),
            powered_switches: BTreeMap::new(),
        }
    }
}

impl RailView for Track {
    fn rail(&self, c: CellVec) -> Option<Rail> {
        self.cells.get(&c.to_array()).copied()
    }

    fn switch_heading(&self, cell: CellVec, from: Heading) -> Option<Heading> {
        let &powered = self.powered_switches.get(&cell.to_array())?;
        switch_exit(self, cell, from, powered)
    }
}

impl VoxelView for Track {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Solid
    }
}

#[test]
fn unpowered_booster_brakes_cart_to_halt() {
    let mut cells = Vec::new();
    for x in 0..16 {
        let r = if (4..=6).contains(&x) {
            Rail::BoosterOff
        } else {
            Rail::Plain
        };
        cells.push(([x, 0, 0], r));
    }
    let track = Track::new(&cells);
    let mut cart = Cart::new(&track, CellVec::new(0, 0, 0), Heading::East).unwrap();
    cart.speed = 10.0;
    let mut wagon = Wagon::Railed(cart);
    let (p, physics) = (CartParams::default(), PhysicsRegistry::with_defaults());
    for _ in 0..60 {
        wagon.step(&track, &track, &p, &physics, CartDrive::default(), 0.05);
    }
    assert!(wagon.is_railed());
    assert_eq!(wagon.speed(), 0.0, "断电加速轨应刹停矿车");
    assert!(wagon.pos().x < 8.0, "不应冲过制动区: {:?}", wagon.pos());
}

#[test]
fn signal_switch_routes_between_straight_and_branch() {
    let mut track = Track::new(&[
        ([0, 0, 0], Rail::Plain),
        ([1, 0, 0], Rail::Plain),
        ([2, 0, 0], Rail::Plain),
        ([1, 0, 1], Rail::Plain),
    ]);
    assert_eq!(
        rail_connections(&track, CellVec::new(1, 0, 0)).len(),
        3,
        "T 字道岔应自动连接三个方向"
    );
    let (p, physics) = (CartParams::default(), PhysicsRegistry::with_defaults());
    let push = CartDrive {
        throttle: 1.0,
        ..Default::default()
    };
    for (powered, expected) in [(false, [2, 0, 0]), (true, [1, 0, 1])] {
        track.powered_switches.insert(coord3([1, 0, 0]), powered);
        let mut wagon = Wagon::Railed(Cart::new(&track, CellVec::ZERO, Heading::East).unwrap());
        for _ in 0..40 {
            wagon.step(&track, &track, &p, &physics, push, 0.05);
        }
        let Wagon::Railed(c) = wagon else {
            panic!("不应脱轨");
        };
        assert_eq!(c.cell.to_array(), expected, "powered={powered}");
    }
}

#[test]
fn auto_corner_connects_without_switch_signal() {
    let track = Track::new(&[
        ([0, 0, 0], Rail::Detector),
        ([1, 0, 0], Rail::Activator),
        ([1, 0, -1], Rail::Plain),
    ]);
    let conns = rail_connections(&track, CellVec::new(1, 0, 0));
    assert_eq!(conns, vec![(Heading::North, 0), (Heading::West, 0)]);
    let mut wagon = Wagon::Railed(Cart::new(&track, CellVec::ZERO, Heading::East).unwrap());
    let (p, physics) = (CartParams::default(), PhysicsRegistry::with_defaults());
    let push = CartDrive {
        throttle: 1.0,
        ..Default::default()
    };
    for _ in 0..40 {
        wagon.step(&track, &track, &p, &physics, push, 0.05);
    }
    let Wagon::Railed(c) = wagon else {
        panic!("不应脱轨");
    };
    assert_eq!(c.cell, CellVec::new(1, 0, -1));
}

#[test]
fn high_fall_reports_impact_speed_for_tnt_cart() {
    let world = GridView::flat();
    let track = Track::new(&[([0, 8, 0], Rail::Plain)]);
    let mut cart = Cart::new(&track, CellVec::new(0, 8, 0), Heading::East).unwrap();
    cart.speed = 10.0;
    let mut wagon = Wagon::Railed(cart);
    let (p, physics) = (CartParams::default(), PhysicsRegistry::with_defaults());
    let mut max_fall = 0.0f32;
    for _ in 0..60 {
        let hit = wagon.step_with_impact(&world, &track, &p, &physics, CartDrive::default(), 0.05);
        max_fall = max_fall.max(hit.fell_speed);
    }
    // 自由落体约 7 格，重力 20，落地速度约为 sqrt(2 * 20 * 7) ≈ 16.7 格/秒。
    assert!(max_fall > 12.0, "高坠应报告显著落地速度：{max_fall}");
}

#[test]
fn functional_cart_helpers_cover_entire_family() {
    let pairs = [
        (CART_KIND, CART_ITEM, true, 0),
        (CART_CHEST_KIND, CART_CHEST_ITEM, false, 27),
        (CART_HOPPER_KIND, CART_HOPPER_ITEM, false, 5),
        (CART_FURNACE_KIND, CART_FURNACE_ITEM, false, 0),
        (CART_TNT_KIND, CART_TNT_ITEM, false, 0),
    ];
    assert_eq!(ALL_CART_KINDS.len(), pairs.len());
    for (kind, item, rideable, slots) in pairs {
        assert!(is_cart_kind(kind));
        assert!(is_cart_item(item));
        assert_eq!(item_of(kind), Some(item));
        assert_eq!(cart_kind_of_item(item), Some(kind));
        assert_eq!(is_rideable_cart(kind), rideable);
        assert_eq!(cart_container_slots(kind), slots);
    }
    assert!(!is_cart_kind("base:boat"));
    assert!(!is_cart_item("boat"));
}
