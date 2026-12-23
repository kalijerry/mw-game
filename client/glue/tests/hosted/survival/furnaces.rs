//! 熔炉窗口：燃料格和成品格拒收别的东西；挖掉熔炉时炉里四格直接进背包。
//! 放燃料、取成品见 `network/tests/live_furnace.rs`。
use crate::kit::run_ms;
use crate::world;
use mw_net_glue::{Stepper, Window};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

fn op(region: Region, kind: u8, slot: usize, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot: slot as u16,
        slot2: 0,
        button: 0,
        count,
    }
}

fn slot_of(b: &Stepper, item: &str) -> usize {
    let id = b.items.id(item).unwrap();
    (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap_or_else(|| panic!("背包里没有 {item}"))
}

fn window(at: BlockPos) -> Window {
    Window::Furnace([at.x, at.y, at.z])
}

/// 服务端记着的熔炉四格：两个原料、燃料、成品。
fn slots(b: &mut Stepper, at: BlockPos) -> [Option<(mw_items::ItemId, u32)>; 4] {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    b.game.install_remote_furnace(at, &data).unwrap();
    let furnace = b.game.furnace_at(at).expect("那里应是熔炉");
    let f = furnace.read().unwrap();
    [0, 1, 2, 3].map(|i| f.slot(i).map(|s| (s.item, s.count)))
}

#[test]
fn the_fuel_and_output_slots_refuse_wrong_items() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([1, 0, -1], "base:furnace").unwrap();
    let at = b.at(1, 0, -1);
    b.hold("dirt", 5).unwrap();
    let from = slot_of(b, "dirt");
    b.slots(window(at), &[op(Region::Player, KIND_CLICK, from, 5)])
        .unwrap();
    for slot in [2, 3] {
        // 服务端拒收时返回原因，不拒收也不能真的放进去，下面统一核对。
        let _ = b.slots(window(at), &[op(Region::Machine, KIND_CLICK, slot, 5)]);
    }
    assert_eq!(slots(b, at), [None; 4]);
    b.until("土还在手里或背包里", |b| {
        b.count("dirt") == 5 || b.inv.cursor.held().is_some_and(|s| s.count == 5)
    })
    .unwrap();
}

#[test]
fn breaking_a_furnace_moves_its_contents_into_the_pack() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([1, 0, -1], "base:furnace").unwrap();
    let at = b.at(1, 0, -1);
    // 生石做原料、不配燃料，炉里的东西不会变。
    for item in ["cobble", "coal"] {
        b.hold(item, 4).unwrap();
    }
    let cobble = slot_of(b, "cobble");
    b.slots(window(at), &[op(Region::Player, KIND_QUICK, cobble, 4)])
        .unwrap();
    run_ms(b, 100);
    let held = slots(b, at);
    let inside: u32 = held.iter().flatten().map(|s| s.1).sum();
    assert!(inside > 0, "炉里应有东西：{held:?}");
    b.hold("iron_pick", 1).unwrap();
    b.aim([1.5, 0.5, -0.5]);
    b.dig([1, 0, -1]).unwrap();
    assert_eq!(b.game.block(at), Some(AIR));
    b.beats_until("炉里的东西进背包", 200, |b| b.count("cobble") == 4)
        .unwrap();
}

#[test]
fn the_look_card_reads_the_furnace_the_server_has() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set([1, 0, -1], "base:furnace").unwrap();
    let at = b.at(1, 0, -1);
    for (item, slot) in [("iron_ore", 0), ("coal", 2)] {
        b.hold(item, 1).unwrap();
        let from = slot_of(b, item);
        b.slots(window(at), &[op(Region::Player, KIND_CLICK, from, 1)])
            .unwrap();
        b.slots(window(at), &[op(Region::Machine, KIND_CLICK, slot, 1)])
            .unwrap();
    }
    run_ms(b, 500);
    // 照桌面端的顺序：准星记下目标，向服务端问，装下回来的内容。
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    let hit = mw_player::Hit {
        cell: mw_player::CellVec::new(at.x, at.y, at.z),
        normal: mw_player::CellVec::Y,
        distance: 2.0,
    };
    b.game.look_info(Some(hit), false).unwrap();
    assert_eq!(b.game.take_looked_chest(), Some(at));
    b.game.install_looked_box(at, &data);
    let card = b.game.look_info(Some(hit), false).unwrap();
    let burning = mw_play::i18n::tr("play.look.furnace.burning");
    assert!(card.lines.contains(&burning), "{:?}", card.lines);
}
