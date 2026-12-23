//! 逐拍推进的台架自检（#2834）：同样的脚本连跑两次，结果一致。
use crate::{feet, world};
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK};
use mw_ui::slots::Region;

/// 让沙子从高处落下、让熔炉烧一段，逐拍记下看到的东西。
fn run() -> (Vec<String>, Vec<u8>) {
    let mut w = world(2026);
    let b = &mut w.bench;
    let base = feet(b).offset([2, 0, 0]);
    let high = base.offset([0, 2, 0]);
    let mut seen = Vec::new();
    let sand = b.block_id("base:sand");
    let line = format!("/setblock {} {} {} base:sand", high.x, high.y, high.z);
    b.command(line, |_| true).unwrap();
    let fell = |b: &mut mw_net_glue::Stepper| b.game.block(base) == Some(sand);
    b.beats_until("沙子落地", 400, fell).unwrap();
    seen.push(format!("fell to {base:?}"));
    let furnace = feet(b).offset([-2, 0, 0]);
    let id = b.block_id("base:furnace");
    let line = format!(
        "/setblock {} {} {} base:furnace",
        furnace.x, furnace.y, furnace.z
    );
    b.command(line, |b| b.game.block(furnace) == Some(id))
        .unwrap();
    // 矿进输入格 0，煤进燃料格 2。
    for (key, cell) in [("iron_ore", 0), ("coal", 2)] {
        b.hold(key, 2).unwrap();
        put_in(b, [furnace.x, furnace.y, furnace.z], key, cell);
    }
    let loaded = b.chest(furnace).unwrap().expect("熔炉有内容");
    b.beats(100).unwrap();
    let burning = b.chest(furnace).unwrap().expect("熔炉有内容");
    assert_ne!(loaded, burning, "走了拍数，熔炉要有进展");
    (seen, burning)
}

/// 把背包里放着 `key` 的那一格整堆点进熔炉的 `cell` 格。
fn put_in(b: &mut Stepper, furnace: [mw_world::Coord; 3], key: &str, cell: u16) {
    let item = b.items.id(key).expect(key);
    let slot = (0..b.inv.inv.len())
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == item))
        .expect(key);
    let click = |region, slot| SlotOp {
        region,
        kind: KIND_CLICK,
        slot,
        slot2: 0,
        button: 0,
        count: 0,
    };
    let ops = [
        click(Region::Player, slot as u16),
        click(Region::Machine, cell),
    ];
    b.slots(Window::Furnace(furnace), &ops).unwrap();
    b.until("物品进了熔炉", |b| b.count(key) == 0).unwrap();
}

#[test]
fn the_same_script_gives_the_same_result_twice() {
    assert_eq!(run(), run());
}
