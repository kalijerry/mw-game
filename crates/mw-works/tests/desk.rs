//! 统筹台从下单到交货：用一张假库网和几座假厂房跑。

mod rig;

use std::collections::BTreeMap;

use mw_works::{Block, DeskState, Kind};
use mw_world::BlockPos;
use rig::{gear_step, plate_step, Rig, DESK, GEAR, MOTOR, ORE, PLATE};

#[test]
fn one_order_runs_through_two_floors() {
    let mut rig = Rig::new();
    rig.works.toggle_reserve(DESK);
    rig.stock.insert(ORE, 1_000);
    rig.order(MOTOR, 8);
    let took = rig.run_until(600, |r| r.stocked(MOTOR) >= 8);
    // 8 台电机要 32 块板，一座厂每秒一块；电机每台 2 秒。做板最慢，32 秒打底。
    assert!((32..=70).contains(&took), "{took}");
    assert_eq!(rig.stocked(MOTOR), 8);
    assert_eq!(rig.stocked(ORE), 1_000 - 32, "不多领料");
    rig.run(2);
    assert_eq!(rig.works.take_milestones().0, 1);
}

#[test]
fn missing_ore_stops_the_order_and_loses_nothing() {
    let mut rig = Rig::new();
    rig.stock.insert(ORE, 10);
    rig.order(MOTOR, 8);
    rig.run(120);
    let view = rig.works.desk_view(DESK).unwrap();
    assert_eq!(view.state, DeskState::Short);
    // 32 份矿到位 10 份，做成 10 块板，其中 8 块变成 2 台电机。
    assert_eq!(view.short, [(ORE, 22)]);
    assert_eq!(rig.restocks.get(&ORE), Some(&32), "请库网把整单要用的补齐");
    assert_eq!((rig.stocked(MOTOR), rig.stocked(PLATE)), (2, 2));
    rig.stock.insert(ORE, 22);
    rig.run_until(200, |r| r.stocked(MOTOR) >= 8);
    assert_eq!((rig.stocked(PLATE), rig.stocked(ORE)), (0, 0));
}

#[test]
fn a_dead_floor_hands_its_share_to_the_others() {
    let mut rig = Rig::new();
    let twin = rig.add_floor(3, plate_step());
    rig.stock.insert(ORE, 1_000);
    rig.order(MOTOR, 8);
    rig.run(3);
    let shares = |r: &Rig| {
        let lines = r.works.desk_view(DESK).unwrap().lines;
        lines.iter().filter(|l| l.item == PLATE).count()
    };
    assert_eq!(shares(&rig), 2, "两座厂分着做板");
    rig.remove_floor(twin);
    rig.run_until(600, |r| r.stocked(MOTOR) >= 8);
}

#[test]
fn the_slowest_part_is_kept_in_stock_afterwards() {
    let mut rig = Rig::new();
    rig.stock.insert(ORE, 1_000);
    rig.order(MOTOR, 64);
    rig.run_until(2_000, |r| r.stocked(MOTOR) >= 64);
    // 用了 256 块板，四分之一是 64 块。
    rig.run_until(300, |r| r.stocked(PLATE) >= 64);
    rig.run(60);
    assert_eq!(rig.stocked(PLATE), 64, "备够就停");
    assert_eq!(rig.works.take_milestones(), (1, 1), "备货不算玩家的总单");
    assert_eq!(rig.works.desk_view(DESK).unwrap().reserves, [(PLATE, 64)]);
}

#[test]
fn turning_reserves_off_leaves_the_stock_alone() {
    let mut rig = Rig::new();
    rig.works.toggle_reserve(DESK);
    rig.stock.insert(ORE, 1_000);
    rig.order(MOTOR, 64);
    rig.run_until(2_000, |r| r.stocked(MOTOR) >= 64);
    rig.run(200);
    assert_eq!(rig.stocked(PLATE), 0);
}

#[test]
fn another_dimension_can_ask_for_goods() {
    let mut rig = Rig::new();
    rig.stock.insert(ORE, 1_000);
    let packer = BlockPos::new(5, 64, 5);
    rig.feeds.insert(packer, DESK);
    let asks = BTreeMap::from([(packer, BTreeMap::from([(PLATE, 20), (99, 7)]))]);
    rig.works.set_asks(asks);
    rig.run(1);
    rig.run_until(200, |r| r.stocked(PLATE) >= 20);
    rig.run(60);
    assert_eq!(rig.stocked(PLATE), 20);
    assert_eq!(rig.restocks.get(&99), Some(&7), "没有厂会做的交给工艺卡");
    assert_eq!(rig.works.take_milestones().0, 0);
}

#[test]
fn a_new_order_pushes_automatic_work_aside() {
    let mut rig = Rig::new();
    let packer = BlockPos::new(5, 64, 5);
    rig.feeds.insert(packer, DESK);
    let asks = BTreeMap::from([(packer, BTreeMap::from([(PLATE, 500)]))]);
    rig.works.set_asks(asks);
    rig.run(12);
    let kind = |r: &Rig| r.works.desk_view(DESK).unwrap().orders[0].kind;
    assert_eq!(kind(&rig), Kind::Remote);
    rig.order(MOTOR, 1);
    assert_eq!(kind(&rig), Kind::Own);
}

#[test]
fn a_full_queue_refuses_and_cancel_frees_it() {
    let mut rig = Rig::new();
    for _ in 0..4 {
        assert!(rig.works.place(DESK, MOTOR));
    }
    assert!(!rig.works.place(DESK, MOTOR));
    assert!(rig.works.cancel(DESK));
    assert!(rig.works.place(DESK, PLATE));
    assert!(!rig.works.place(BlockPos::new(9, 9, 9), PLATE));
}

#[test]
fn no_power_freezes_the_desk() {
    let mut rig = Rig::new();
    rig.stock.insert(ORE, 100);
    rig.order(MOTOR, 1);
    rig.works.set_power(DESK, false);
    rig.run(60);
    assert_eq!(rig.stocked(ORE), 100);
    let state = |r: &Rig| r.works.desk_view(DESK).unwrap().state;
    assert_eq!(state(&rig), DeskState::NoPower);
    rig.works.set_power(DESK, true);
    rig.run_until(60, |r| r.stocked(MOTOR) >= 1);
}

#[test]
fn saving_midway_changes_nothing() {
    let mut rig = Rig::new();
    rig.stock.insert(ORE, 1_000);
    rig.order(MOTOR, 8);
    rig.run(17);
    let name = |i: u32| Some(format!("base:i{i}"));
    let id = |k: &str| k.strip_prefix("base:i").and_then(|n| n.parse().ok());
    let bytes = rig.works.save(&name);
    let mut back = Rig::new().works;
    back.load(&bytes, &id).unwrap();
    assert_eq!(back.save(&name), bytes);
    let mut twin = rig.clone();
    twin.works = back;
    rig.run(100);
    twin.run(100);
    assert_eq!(rig.stock, twin.stock);
    assert_eq!(rig.works.save(&name), twin.works.save(&name));
    assert!(twin.works.load(&bytes[..bytes.len() - 1], &id).is_err());
    assert_eq!(Block::ALL.len(), 4);
}

/// 拆厂房不丢料：厂务口手上的放回库网。
#[test]
fn goods_in_a_gate_come_back_when_its_floor_is_gone() {
    let mut rig = Rig::new();
    rig.stock.insert(PLATE, 40);
    rig.order(MOTOR, 8);
    rig.run(2);
    assert!(rig.stocked(PLATE) < 40);
    let inside = rig.inside(2);
    rig.remove_floor(BlockPos::new(2, 64, 0));
    rig.run(2);
    assert_eq!(rig.stocked(PLATE) + inside, 40);
}

#[test]
fn a_solved_schedule_works_on_the_next_order_with_idle_floors() {
    let took = |scheduled: bool| {
        let mut rig = Rig::new();
        rig.scheduled = scheduled;
        rig.add_floor(3, gear_step());
        rig.works.toggle_reserve(DESK);
        rig.stock.insert(ORE, 1_000);
        rig.order(MOTOR, 64);
        rig.order(GEAR, 64);
        let took = rig.run_until(2_000, |r| r.stocked(MOTOR) >= 64 && r.stocked(GEAR) >= 64);
        rig.run(60);
        assert_eq!((rig.stocked(MOTOR), rig.stocked(GEAR)), (64, 64), "不多做");
        assert_eq!(rig.stocked(ORE), 1_000 - 256 - 64, "不多领料");
        assert_eq!(rig.works.take_milestones().0, 2);
        took
    };
    let (plain, tuned) = (took(false), took(true));
    assert!(tuned + 50 < plain, "{tuned} 对 {plain}");
}

#[test]
fn a_solved_schedule_does_not_let_the_next_order_eat_the_first_ones_ore() {
    let mut rig = Rig::new();
    rig.scheduled = true;
    rig.add_floor(3, gear_step());
    rig.works.toggle_reserve(DESK);
    rig.stock.insert(ORE, 32);
    rig.order(MOTOR, 8);
    rig.order(GEAR, 8);
    rig.run_until(600, |r| r.stocked(MOTOR) >= 8);
    assert_eq!(rig.stocked(GEAR), 0);
}
