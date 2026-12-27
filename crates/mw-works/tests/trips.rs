//! 胶囊往返的账：每一步都核对货和胶囊的总数不变。

use std::collections::BTreeMap;

use mw_works::{Berth, Named, Stop, Trips, Yard};
use mw_world::BlockPos;

const T5: &str = "bulk_capsule_t5";
const T6: &str = "bulk_capsule_t6";

fn stop(dim: &str, x: i32) -> Stop {
    Stop {
        dim: dim.into(),
        pos: BlockPos::new(x.into(), 64, 0),
    }
}

/// 每台设备自己一张网。`goal` 是拆包器想备到几件。
#[derive(Clone)]
struct Depot {
    at: Stop,
    packer: bool,
    channel: u8,
    online: bool,
    room: u64,
    stock: BTreeMap<String, u64>,
    goal: BTreeMap<String, u64>,
    asked: Named,
}

#[derive(Clone, Default)]
struct World {
    depots: Vec<Depot>,
    steps: u32,
    /// 打包器那头算好了航线。
    routed: bool,
}

impl World {
    fn add(&mut self, at: Stop, packer: bool, stock: &[(&str, u64)], goal: &[(&str, u64)]) {
        let map = |goods: &[(&str, u64)]| goods.iter().map(|g| (g.0.to_owned(), g.1)).collect();
        self.depots.push(Depot {
            at,
            packer,
            channel: 0,
            online: true,
            room: u64::MAX,
            stock: map(stock),
            goal: map(goal),
            asked: Vec::new(),
        });
    }

    fn have(&self, i: usize, item: &str) -> u64 {
        self.depots[i].stock.get(item).copied().unwrap_or(0)
    }
}

impl Yard for World {
    fn berths(&mut self) -> Vec<Berth> {
        let live = self.depots.iter().filter(|d| d.online);
        live.map(|d| Berth {
            at: d.at.clone(),
            packer: d.packer,
            channel: d.channel,
            net: d.at.pos,
            routed: d.packer && self.routed,
            wants: (d.goal.iter())
                .map(|(k, n)| (k.clone(), n.saturating_sub(*d.stock.get(k).unwrap_or(&0))))
                .filter(|w| w.1 > 0)
                .collect(),
        })
        .collect()
    }

    fn spare(&mut self, at: &Stop, item: &str) -> u64 {
        let depot = self.depots.iter().find(|d| d.at == *at).unwrap();
        depot.stock.get(item).copied().unwrap_or(0)
    }

    fn step(&mut self, at: &Stop, take: Named, give: Named, _: &Trips) -> bool {
        let depot = self.depots.iter_mut().find(|d| d.at == *at).unwrap();
        if give.iter().map(|g| g.1).sum::<u64>() > depot.room {
            return false;
        }
        for (item, n) in take {
            *depot.stock.get_mut(&item).unwrap() -= n;
        }
        for (item, n) in give {
            *depot.stock.entry(item).or_default() += n;
        }
        self.steps += 1;
        true
    }

    fn ask(&mut self, at: &Stop, goods: Named, _: &Trips) {
        let depot = self.depots.iter_mut().find(|d| d.at == *at).unwrap();
        depot.asked = goods;
    }
}

/// 库里和路上一共有几件；胶囊自己也算。
fn sum(world: &World, trips: &Trips, item: &str) -> u64 {
    let home: u64 = (0..world.depots.len()).map(|i| world.have(i, item)).sum();
    let goods = trips.all().iter().flat_map(|t| &t.goods);
    let flying: u64 = goods.filter(|g| g.0 == item).map(|g| g.1).sum();
    let shells = trips.all().iter().filter(|t| match t.size {
        0 => item == T5,
        1 => item == T6,
        _ => false,
    });
    home + flying + shells.count() as u64
}

/// 从 `from` 秒走到 `to` 秒，每秒都对账。
fn run(world: &mut World, trips: &mut Trips, seconds: std::ops::Range<u64>) -> u32 {
    let mut landed = 0;
    for s in seconds {
        let before = ["ore", T5, T6].map(|i| sum(world, trips, i));
        landed += trips.tick(s * 1_000, world);
        assert_eq!(
            before,
            ["ore", T5, T6].map(|i| sum(world, trips, i)),
            "第 {s} 秒"
        );
    }
    landed
}

#[test]
fn a_capsule_crosses_and_the_shell_comes_home() {
    let mut world = World::default();
    world.add(stop("far", 0), true, &[("ore", 5_000), (T5, 1)], &[]);
    world.add(stop("main", 0), false, &[], &[("ore", 1_024)]);
    let mut trips = Trips::default();
    // 1024 件：飞 60 秒加拆 0.25 秒，第 61 秒那一拍收到。
    assert_eq!(run(&mut world, &mut trips, 0..61), 0);
    assert_eq!((world.have(0, "ore"), world.have(0, T5)), (3_976, 0));
    assert_eq!(run(&mut world, &mut trips, 61..62), 1);
    assert_eq!(world.have(1, "ore"), 1_024);
    // 空胶囊再飞 60 秒。
    run(&mut world, &mut trips, 62..121);
    assert_eq!(world.have(0, T5), 0);
    run(&mut world, &mut trips, 121..122);
    assert_eq!((world.have(0, T5), trips.all().len()), (1, 0));
    assert_eq!(world.steps, 3);
}

#[test]
fn the_same_gap_is_not_served_twice() {
    let mut world = World::default();
    world.add(stop("main", 0), true, &[("ore", 9_000), (T5, 4)], &[]);
    world.add(stop("main", 9), false, &[], &[("ore", 6_000)]);
    let mut trips = Trips::default();
    // 一颗装 4096，隔 5 秒再发 1904，之后不再发。
    run(&mut world, &mut trips, 0..60);
    assert_eq!((world.have(0, "ore"), world.have(1, "ore")), (3_000, 6_000));
    assert_eq!(world.have(0, T5), 4);
}

#[test]
fn small_change_waits_until_it_is_worth_a_trip() {
    let mut world = World::default();
    world.add(stop("main", 0), true, &[("ore", 255), (T5, 1)], &[]);
    world.add(stop("main", 9), false, &[], &[("ore", 1_000)]);
    let mut trips = Trips::default();
    run(&mut world, &mut trips, 0..5);
    assert!(trips.all().is_empty());
    assert_eq!(world.depots[0].asked, [("ore".to_owned(), 1_000)]);
    *world.depots[0].stock.get_mut("ore").unwrap() += 1;
    trips.tick(5_000, &mut world);
    assert_eq!(trips.all().len(), 1);
    // 已经在路上的不再催。
    assert_eq!(world.depots[0].asked, [("ore".to_owned(), 744)]);
}

#[test]
fn a_full_net_keeps_the_capsule_waiting() {
    let mut world = World::default();
    world.add(stop("main", 0), true, &[("ore", 300), (T5, 1)], &[]);
    world.add(stop("main", 9), false, &[], &[("ore", 300)]);
    world.depots[1].room = 299;
    let mut trips = Trips::default();
    assert_eq!(run(&mut world, &mut trips, 0..200), 0);
    assert_eq!(trips.all()[0].goods, [("ore".to_owned(), 300)]);
    world.depots[1].room = 300;
    assert_eq!(run(&mut world, &mut trips, 200..201), 1);
}

#[test]
fn goods_come_back_when_the_far_end_is_gone() {
    let mut world = World::default();
    world.add(stop("main", 0), true, &[("ore", 300), (T5, 1)], &[]);
    world.add(stop("main", 9), false, &[], &[("ore", 300)]);
    let mut trips = Trips::default();
    run(&mut world, &mut trips, 0..1);
    (world.depots[1].online, world.depots[0].online) = (false, false);
    // 10.1 秒到，再等 60 秒，飞回 10 秒；打包器也不在，就一直等。
    run(&mut world, &mut trips, 1..300);
    assert!(trips.all()[0].back);
    assert_eq!(sum(&world, &trips, "ore"), 300);
    // 原来那台没了，同频道的另一台收下。
    world.add(stop("main", 20), true, &[], &[]);
    run(&mut world, &mut trips, 300..301);
    assert_eq!((world.have(2, "ore"), world.have(2, T5)), (300, 1));
}

#[test]
fn channels_do_not_mix() {
    let mut world = World::default();
    world.add(stop("main", 0), true, &[("ore", 300), (T5, 1)], &[]);
    world.add(stop("main", 9), false, &[], &[("ore", 300)]);
    world.depots[1].channel = 3;
    let mut trips = Trips::default();
    run(&mut world, &mut trips, 0..30);
    assert_eq!(world.have(1, "ore"), 0);
    assert!(world.depots[0].asked.is_empty());
}

#[test]
fn a_saved_ledger_finishes_the_same_way() {
    let mut world = World::default();
    world.add(stop("far", 0), true, &[("ore", 9_000), (T6, 2)], &[]);
    world.add(stop("main", 0), false, &[], &[("ore", 9_000)]);
    let mut trips = Trips::default();
    run(&mut world, &mut trips, 0..30);
    let mut copy = (world.clone(), Trips::decode(&trips.encode()).unwrap());
    assert_eq!(copy.1.all(), trips.all());
    run(&mut world, &mut trips, 30..200);
    run(&mut copy.0, &mut copy.1, 30..200);
    assert_eq!(world.depots[1].stock, copy.0.depots[1].stock);
    assert_eq!(world.have(1, "ore"), 9_000);
    assert!(Trips::decode(&trips.encode()[..3]).is_err());
}

#[test]
fn a_solved_route_halves_the_flight_both_ways() {
    let landed = |routed: bool| {
        let mut world = World {
            routed,
            ..World::default()
        };
        world.add(stop("far", 0), true, &[("ore", 4_096), (T5, 1)], &[]);
        world.add(stop("main", 0), false, &[], &[("ore", 4_096)]);
        let mut trips = Trips::default();
        let mut arrived = None;
        for second in 0..300 {
            run(&mut world, &mut trips, second..second + 1);
            if world.have(1, "ore") == 4_096 {
                arrived.get_or_insert(second);
            }
            if let (1, Some(first)) = (world.have(0, T5), arrived) {
                return (first, second);
            }
        }
        panic!("胶囊没回来");
    };
    // 拆包一秒不变，飞行一分钟变半分钟。
    assert_eq!(landed(false), (61, 121));
    assert_eq!(landed(true), (31, 61));
}
