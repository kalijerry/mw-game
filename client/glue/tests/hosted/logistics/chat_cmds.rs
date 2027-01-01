//! 聊天指令在本地服务上的行为：雕刻、调时间（界面层旧单机测试随 #3352 删，这里是服务端用例）。
use crate::{creative, feet, world, World};
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

/// 发一条指令，返回服务端认不认和回话。
fn say(b: &mut Stepper, line: &str) -> (bool, String) {
    let seen = b.net.replies.len();
    b.command(line.into(), |b| b.net.replies.len() > seen)
        .unwrap();
    b.net.replies[seen].clone()
}

fn ok(b: &mut Stepper, line: &str) -> String {
    let (ok, said) = say(b, line);
    assert!(ok, "{line}: {said}");
    said
}

fn corners(b: &mut Stepper, from: BlockPos) {
    let to = from.offset([2, 2, 2]);
    ok(b, &format!("//pos1 {} {} {}", from.x, from.y, from.z));
    ok(b, &format!("/edit pos2 {} {} {}", to.x, to.y, to.z));
}

#[test]
fn region_ops_clipboard_rotate_paste_undo_redo() {
    let mut w = world(7);
    let b = &mut w.bench;
    let base = feet(b).offset([0, 6, 0]);
    let stone = b.block_id("base:stone");
    let dirt = b.block_id("base:dirt");
    let inner = base.offset([1, 1, 1]);
    let is = |b: &mut Stepper, edge, middle| {
        b.sync(base).unwrap();
        assert_eq!((b.game.block(base), b.game.block(inner)), (edge, middle));
    };

    corners(b, base);
    assert!(ok(b, "//size").contains("27"));
    ok(b, "//expand 1 up");
    ok(b, "//contract 1 up");
    // 扩缩过的选区不是原来那一块了，重新框。
    corners(b, base);
    ok(b, "//set stone");
    is(b, Some(stone), Some(stone));
    ok(b, "//walls dirt");
    is(b, Some(dirt), Some(stone));
    ok(b, "//replace stone air");
    is(b, Some(dirt), Some(AIR));
    ok(b, "//copy");
    ok(b, "//rotate 90");
    ok(b, "//paste -a");
    ok(b, "//undo");
    ok(b, "//redo");
    // 连退三步回到最初的 //set stone。
    ok(b, "//undo 3");
    is(b, Some(stone), Some(stone));
    ok(b, "//sel");
    assert!(!say(b, "//size").0, "清掉选区以后没有大小可报");
}

#[test]
fn shapes_and_terrain_ops_run_and_stateful_blocks_are_refused() {
    let mut w = world(7);
    let b = &mut w.bench;
    let center = feet(b);
    let stone = b.block_id("base:stone");
    for line in ["//sphere stone 2", "//cyl stone 2 2", "//pyramid stone 2"] {
        ok(b, line);
    }
    b.sync(center).unwrap();
    assert_eq!(b.game.block(center), Some(stone));
    let base = center.offset([0, 6, 0]);
    corners(b, base);
    ok(b, "//smooth 1");
    ok(b, "//drain 2");
    b.sync(base).unwrap();
    let before = b.game.block(base);
    let (accepted, said) = say(b, "//set chest_iron");
    assert!(!accepted, "带状态的方块应被拒绝：{said}");
    b.sync(base).unwrap();
    assert_eq!(b.game.block(base), before);
}

#[test]
fn setting_the_time_of_day_leaves_a_burning_furnace_alone() {
    let World {
        bench: mut b,
        dir: _,
        _tmp,
    } = world(7);
    b.set([1, 0, -1], "base:furnace").unwrap();
    let at = b.at(1, 0, -1);
    for item in ["copper_ore", "coal"] {
        b.hold(item, 4).unwrap();
        let id = b.items.id(item).unwrap();
        let from = (0..36)
            .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
            .unwrap();
        let op = SlotOp {
            region: Region::Player,
            kind: KIND_QUICK,
            slot: from as u16,
            slot2: 0,
            button: 0,
            count: 4,
        };
        b.slots(Window::Furnace([at.x, at.y, at.z]), &[op]).unwrap();
    }
    b.beats(100).unwrap();
    ok(&mut b, "/tick freeze on");
    b.sync(at).unwrap();
    let before = b.chest(at).unwrap().expect("那里应是熔炉");
    ok(&mut b, "/time set day");
    b.beats(20).unwrap();
    b.sync(at).unwrap();
    // 整份炉子数据（四格、进度、剩余燃料）一个字节都没动。
    assert_eq!(b.chest(at).unwrap(), Some(before));
}

#[test]
fn creative_and_survival_share_one_inventory() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.hold("stone", 7).unwrap();
    creative(b);
    b.beats(20).unwrap();
    assert_eq!(b.count("stone"), 7, "切到创造背包不换");
    ok(b, "/gamemode survival");
    b.beats(20).unwrap();
    assert_eq!(b.count("stone"), 7, "切回生存背包不变");
}
