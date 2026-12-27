//! 库存传感器和阈值开关接信号电路：按成品箱的存量开停粉碎机。

mod circuit_rig;

use circuit_rig::*;
use mw_circuit::Piece;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_factory::CoverWant;
use mw_world::BlockPos;

/// 贴着箱子的一格。
const SWITCH: BlockPos = BlockPos::new(6, 4, 8);

fn rig(block: &str) -> Rig {
    let mut r = Rig::open();
    r.place(SWITCH, block);
    for x in 4..=6 {
        r.part([x, 5, 8], Piece::Wire(0));
    }
    r.run(50, 1_000);
    r
}

fn set_chest(r: &mut Rig, count: u32) {
    let item = r.ore();
    let chest = r.chests.chest_at(&r.world, CHEST).unwrap();
    let mut chest = chest.write().unwrap();
    let held = chest.count_of(item);
    if count > held {
        chest.give(Stack {
            item,
            count: count - held,
        });
    } else {
        let mut left = held - count;
        while left > 0 {
            left -= chest.take(left, &|_| true).unwrap().count;
        }
    }
}

#[test]
fn the_line_stops_when_stock_is_full_and_resumes_only_when_low() {
    let mut r = rig("base:threshold_switch");
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(!r.stopped(), "空箱子要开工");
    // 一箱 1728 件：九成是 1556，五成是 864。
    set_chest(&mut r, 1_600);
    r.run(50, 1_000);
    assert!(r.stopped());
    set_chest(&mut r, 1_000);
    r.run(50, 1_000);
    assert!(r.stopped(), "两条线之间保持停着");
    set_chest(&mut r, 800);
    r.run(50, 1_000);
    assert!(!r.stopped());
    set_chest(&mut r, 1_000);
    r.run(50, 1_000);
    assert!(!r.stopped(), "两条线之间保持开着");
}

#[test]
fn right_click_moves_to_another_band() {
    let mut r = rig("base:threshold_switch");
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    set_chest(&mut r, 400);
    r.run(50, 1_000);
    assert!(!r.stopped());
    // 第三档盯原料仓：到五成才开。
    assert!(r.factory.industry.use_block(SWITCH));
    assert!(r.factory.industry.use_block(SWITCH));
    r.run(50, 1_000);
    assert!(r.stopped());
    set_chest(&mut r, 900);
    r.run(50, 1_000);
    assert!(!r.stopped());
}

#[test]
fn the_sensor_sends_how_full_the_chest_is() {
    let mut r = rig("base:sensor_stock");
    assert_eq!(r.circuit.level([5, 5, 8]), 0);
    set_chest(&mut r, 864);
    r.run(50, 1_000);
    // 半箱是 7.5，向上取整；线每走一格减一。
    assert_eq!(r.circuit.level([6, 5, 8]), 8);
    r.place(SWITCH, "base:chest");
    r.run(50, 1_000);
    assert_eq!(r.circuit.level([6, 5, 8]), 0);
}
