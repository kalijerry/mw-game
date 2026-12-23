//! 自动合成器：漏斗补料和取成品，拉杆每接通一次做一份。
use super::kit::{fill, held, run_ms};
use super::world;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;
use mw_world::BlockPos;

/// 从背包拿起整堆 `item`，放进合成器的第 `slot` 格。
fn pattern(b: &mut Stepper, at: BlockPos, slot: u16, item: &str) {
    b.hold(item, 1).unwrap();
    let id = b.items.id(item).unwrap();
    let from = (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap();
    let click = |region, slot| SlotOp {
        region,
        kind: KIND_CLICK,
        slot,
        slot2: 0,
        button: 0,
        count: 1,
    };
    let ops = [
        click(Region::Player, from as u16),
        click(Region::Machine, slot),
    ];
    b.slots(Window::Container([at.x, at.y, at.z]), &ops)
        .unwrap();
}

#[test]
fn each_rising_edge_crafts_once_between_two_hoppers() {
    let mut w = world(7);
    let b = &mut w.bench;
    // 先放容器、摆样子、装料，再搭漏斗：视线被挡住的容器服务端不让碰。
    b.set([2, 5, 0], "base:chest").unwrap();
    b.set([2, 3, 0], "base:crafter").unwrap();
    let (input, crafter, output) = (b.at(2, 5, 0), b.at(2, 3, 0), b.at(2, 1, 0));
    pattern(b, crafter, 4, "log");
    fill(b, input, "log", 3);
    b.set([2, 1, 0], "base:chest").unwrap();
    b.set([2, 2, 0], "base:hopper_floor").unwrap();
    b.set([2, 4, 0], "base:hopper_floor").unwrap();
    run_ms(b, 4_000);
    assert_eq!(held(b, crafter, "log"), 4, "漏斗补进摆好样子的格");
    assert_eq!(held(b, output, "plank"), 0, "没有信号不做");
    // 拉杆要有东西垫着，不然会掉下来。
    b.set([3, 2, 0], "base:stone").unwrap();
    for made in [4, 8] {
        b.set([3, 3, 0], "base:lever_on").unwrap();
        run_ms(b, 2_000);
        assert_eq!(held(b, output, "plank"), made, "一直接通只做一份");
        b.set([3, 3, 0], "base:lever").unwrap();
        run_ms(b, 500);
    }
    assert_eq!(held(b, crafter, "log"), 2);
}
