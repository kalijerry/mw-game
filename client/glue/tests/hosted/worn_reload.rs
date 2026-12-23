//! 带数据的物品（磨损过的工具）放进箱子、熔炉，或随死亡进遗物箱，重开后数据还在。
use super::{view, world, World};
use mw_items::TOOL_WEAR_KEY;
use mw_mod_containers::Containers;
use mw_net_glue::{Stepper, Window};
use mw_player::FrameInput;
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

const PICK: &str = "wooden_pick";
/// 要挖的那一格：脚边地面。
const AT: [i32; 3] = [1, -1, 0];

fn held_wear(b: &Stepper) -> Option<u32> {
    let (left, max) = b.inv.held().and_then(|s| b.items.tool_durability(s))?;
    Some(max - left)
}

/// 要一把新木镐，挖 `times` 块石头磨它。
fn worn_pick(b: &mut Stepper, times: u32) {
    b.hold(PICK, 1).unwrap();
    for _ in 0..times {
        b.set(AT, "base:stone").unwrap();
        for _ in 0..10 {
            b.frame(FrameInput::default());
        }
        b.aim([1.5, -0.02, 0.5]);
        let at = b.at(AT[0], AT[1], AT[2]);
        let mut frames = 0;
        while b.game.block(at) != Some(AIR) {
            assert!(frames < 2000, "挖不开石头");
            b.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
            frames += 1;
        }
        b.settle().unwrap();
        b.beats(5).unwrap();
    }
    b.until("磨损", |b| held_wear(b) == Some(times)).unwrap();
}

fn op(region: Region, kind: u8, slot: u16, count: u32) -> SlotOp {
    SlotOp {
        region,
        kind,
        slot,
        slot2: 0,
        button: 0,
        count,
    }
}

/// 容器里各把木镐的（格号，磨损）。
fn picks(b: &mut Stepper, pos: BlockPos) -> Vec<(u16, u32)> {
    let data = b.chest(pos).unwrap().expect("那里是容器");
    let all = Containers::decode(&data, b.items.clone()).unwrap();
    let slots = all.get([pos.x, pos.y, pos.z]).unwrap().keyed();
    let mut out = Vec::new();
    for (i, slot) in slots.iter().enumerate() {
        let Some((key, _)) = slot.as_ref().filter(|(k, _)| k.item == PICK) else {
            continue;
        };
        let (_, bytes) = key
            .data
            .iter()
            .find(|(k, _)| k == TOOL_WEAR_KEY)
            .expect("磨损数据还在");
        let wear = u32::from_le_bytes(bytes.as_slice().try_into().unwrap());
        out.push((i as u16, wear));
    }
    out
}

fn wears(b: &mut Stepper, pos: BlockPos) -> Vec<u32> {
    picks(b, pos).into_iter().map(|p| p.1).collect()
}

/// 熔炉第一原料格里那把木镐的磨损。
fn furnace_wear(b: &mut Stepper, pos: BlockPos) -> u32 {
    let data = b.chest(pos).unwrap().expect("那里应是熔炉");
    b.game.install_remote_furnace(pos, &data).unwrap();
    let furnace = b.game.furnace_at(pos).expect("那里应是熔炉");
    let stack = furnace.read().unwrap().slot(0).expect("原料格里有镐");
    let (left, max) = b.items.tool_durability(stack).unwrap();
    max - left
}

#[test]
fn worn_tools_in_a_chest_a_furnace_and_a_death_relic_survive_reload() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.set([-2, 0, 0], "base:chest").unwrap();
    b.set([-2, 0, 1], "base:furnace").unwrap();
    b.beats(3).unwrap();
    let (chest, furnace) = (b.at(-2, 0, 0), b.at(-2, 0, 1));

    worn_pick(&mut b, 1);
    let put = op(Region::Player, KIND_QUICK, b.inv.selected as u16, 1);
    b.slots(Window::Container([chest.x, chest.y, chest.z]), &[put])
        .unwrap();
    b.until("进了箱子", |b| b.count(PICK) == 0).unwrap();

    worn_pick(&mut b, 2);
    let clicks = [
        op(Region::Player, KIND_CLICK, b.inv.selected as u16, 0),
        op(Region::Machine, KIND_CLICK, 0, 0),
    ];
    b.slots(Window::Furnace([furnace.x, furnace.y, furnace.z]), &clicks)
        .unwrap();
    b.until("进了熔炉", |b| b.count(PICK) == 0).unwrap();

    worn_pick(&mut b, 3);
    b.command("/kill".into(), |b| b.net.died.is_some()).unwrap();
    let relic = b.net.died.take().unwrap().1.expect("有遗物箱");
    b.until("身上空了", |b| b.count(PICK) == 0).unwrap();
    assert!(b.game.request_remote_respawn());
    b.frame(FrameInput::default());
    b.settle().unwrap();

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    for pos in [chest, furnace, relic] {
        b.until("区块", |b| b.game.block(pos).is_some()).unwrap();
    }
    assert_eq!(wears(&mut b, chest), [1]);
    assert_eq!(furnace_wear(&mut b, furnace), 2);
    let kept = picks(&mut b, relic);
    assert_eq!(kept.iter().map(|p| p.1).collect::<Vec<_>>(), [3]);

    // 从遗物箱取回来，再重开：箱里不再有，身上那把磨损没变。
    let take = op(Region::Machine, KIND_QUICK, kept[0].0, 1);
    b.slots(Window::Container([relic.x, relic.y, relic.z]), &[take])
        .unwrap();
    b.until("取回", |b| b.count(PICK) == 1).unwrap();
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("区块", |b| b.game.block(relic).is_some()).unwrap();
    b.until("背包", |b| b.count(PICK) == 1).unwrap();
    let item = b.items.id(PICK).unwrap();
    let held = b.inv.inv.slots().iter().chain(b.inv.pack.slots());
    let pick = held.flatten().find(|s| s.item == item).copied().unwrap();
    let (left, max) = b.items.tool_durability(pick).unwrap();
    assert_eq!(max - left, 3);
    assert!(wears(&mut b, relic).is_empty());
}
