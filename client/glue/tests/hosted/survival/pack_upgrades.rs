//! 背包升级经过服务端的整条路：装上、设置、各效果、数量守恒和重开存档。
use super::throws::throw;
use crate::{feet, look_down, right_click, view, world, World};
use mw_items::pack_upgrades::UpgradeKind;
use mw_net_glue::{Stepper, Window};
use mw_play::LockWindow;
use mw_player::{FrameInput, MoveInput};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::{Region, FILTER_MODE};
use std::time::{Duration, Instant};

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

fn click(b: &mut Stepper, region: Region, slot: usize) {
    b.slots(Window::Inventory, &[op(region, KIND_CLICK, slot, 0)])
        .unwrap();
}

fn find(b: &Stepper, key: &str) -> usize {
    let item = b.items.id(key).expect(key);
    let has = |i: &usize| b.inv.inv.get(*i).is_some_and(|s| s.item == item);
    (0..b.inv.inv.len()).find(has).expect(key)
}

/// 背上加固背包。
fn wear(b: &mut Stepper) {
    b.hold("frame_pack", 1).unwrap();
    let from = find(b, "frame_pack");
    click(b, Region::Player, from);
    click(b, Region::Back, 0);
    b.until("背上了", |b| b.inv.back.get(0).is_some()).unwrap();
}

fn fitted(b: &Stepper) -> Vec<UpgradeKind> {
    let list = b.inv.pack_upgrades(&b.items);
    list.iter().map(|u| u.kind).collect()
}

/// 把一件升级装进下一个空格。
fn install(b: &mut Stepper, kind: UpgradeKind) {
    let at = fitted(b).len();
    b.hold(kind.key(), 1).unwrap();
    let from = find(b, kind.key());
    click(b, Region::Player, from);
    click(b, Region::PackUpgrade, at);
    b.until("装上了", |b| fitted(b).contains(&kind)).unwrap();
    assert_eq!(b.count(kind.key()), 0, "升级件装上后不再占背包格");
}

fn ground(b: &Stepper, key: &str) -> u32 {
    let id = b.items.id(key).expect(key);
    let drops = b.game.loose_items().filter(|d| d.item == id.0);
    drops.map(|d| d.count).sum()
}

/// 低头把手上这格丢出 `count` 件。
fn drop_held(b: &mut Stepper, key: &str, count: u32) {
    b.hold(key, count).unwrap();
    look_down(b);
    let slot = b.inv.selected as u8;
    throw(b, slot, count).unwrap();
    b.until("丢在地上", |b| ground(b, key) == count).unwrap();
}

#[test]
fn settings_travel_with_the_pack_and_filtered_drops_stay_on_the_ground() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    wear(&mut b);
    install(&mut b, UpgradeKind::Pickup);

    // 名单放入泥土，再改成“名单内除外”。名单格不拿走手上的东西。
    b.hold("dirt", 1).unwrap();
    let from = find(&b, "dirt");
    click(&mut b, Region::Player, from);
    click(&mut b, Region::PackFilter, 0);
    click(&mut b, Region::PackFilter, FILTER_MODE);
    click(&mut b, Region::Player, from);
    let listed = |b: &Stepper| {
        let u = b.inv.pack_upgrades(&b.items).remove(0);
        u.except && u.filter == ["dirt"]
    };
    b.until("设置生效", |b| listed(b) && b.count("dirt") == 1)
        .unwrap();

    drop_held(&mut b, "dirt", 3);
    b.beats(100).unwrap();
    assert_eq!((b.count("dirt"), ground(&b, "dirt")), (1, 3));

    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("背包回来了", |b| fitted(b) == [UpgradeKind::Pickup])
        .unwrap();
    assert!(listed(&b), "重开后名单还在");

    // 取下升级后照常捡起，件数不多不少。
    click(&mut b, Region::PackUpgrade, 0);
    b.until("取下了", |b| fitted(b).is_empty()).unwrap();
    b.beats_until("吸回背包", 200, |b| {
        (b.count("dirt"), ground(b, "dirt")) == (4, 0)
    })
    .unwrap();
}

#[test]
fn compaction_and_quick_deposit_move_every_item_exactly_once() {
    let mut w = world(2026);
    let b = &mut w.bench;
    wear(b);

    // 脚下换成箱子，先手动放一枚铜锭进去，作为“同种”的样子。
    b.set([0, -1, 0], "base:chest").unwrap();
    let chest = b.at(0, -1, 0);
    let stored = |b: &mut Stepper, key: &str| {
        let data = b.chest(chest).unwrap().expect("箱子");
        let (_, data) = LockWindow::window(&data).unwrap();
        b.game.install_looked_box(chest, data);
        let item = b.items.id(key).unwrap().0;
        let shared = b.game.chest_at(chest).unwrap();
        let n = shared.read().unwrap().count_of(item);
        n
    };
    b.hold("copper_ingot", 1).unwrap();
    let held = find(b, "copper_ingot");
    let into = op(Region::Player, KIND_QUICK, held, 1);
    b.slots(Window::Container([chest.x, chest.y, chest.z]), &[into])
        .unwrap();
    b.until("放进去了", |b| b.count("copper_ingot") == 0)
        .unwrap();

    install(b, UpgradeKind::Compact);
    b.hold("copper_ingot", 20).unwrap();
    let from = find(b, "copper_ingot");
    b.slots(
        Window::Inventory,
        &[op(Region::Player, KIND_QUICK, from, 20)],
    )
    .unwrap();
    b.beats_until("压成块", 100, |b| {
        (b.count("copper_block"), b.count("copper_ingot")) == (2, 2)
    })
    .unwrap();
    install(b, UpgradeKind::Deposit);

    // 空着手，潜行右键。
    let empty = (0..9).find(|&i| b.inv.inv.get(i).is_none()).unwrap();
    b.frame(FrameInput {
        slot_key: Some(empty),
        ..Default::default()
    });
    look_down(b);
    let sneak = MoveInput {
        sneak: true,
        ..Default::default()
    };
    b.frame(FrameInput {
        movement: sneak,
        ..Default::default()
    });
    b.frame(FrameInput {
        movement: sneak,
        use_pressed: true,
        use_held: true,
        ..Default::default()
    });
    b.settle().unwrap();
    b.beats_until("存进箱子", 100, |b| b.count("copper_ingot") == 0)
        .unwrap();
    // 只存箱子里已有的那种：两枚铜锭进去，铜块留在身上。
    assert_eq!(stored(b, "copper_ingot"), 3);
    assert_eq!((stored(b, "copper_block"), b.count("copper_block")), (0, 2));
}

#[test]
fn a_hungry_player_is_fed_from_the_pack() {
    let mut w = world(2026);
    let b = &mut w.bench;
    wear(b);
    install(b, UpgradeKind::Feed);
    // 埋进石头掉血，回血把饱腹耗掉一截。
    b.set([0, 1, 0], "base:stone").unwrap();
    b.set([0, 0, 0], "base:stone").unwrap();
    b.beats(100).unwrap();
    b.set([0, 0, 0], "base:air").unwrap();
    b.set([0, 1, 0], "base:air").unwrap();
    b.beats(300).unwrap();
    b.command("/heal".into(), |b| {
        b.game.vitals_view().health == b.game.vitals_view().max_health
    })
    .unwrap();
    b.hold("berry", 64).unwrap();
    b.beats_until("自己吃了", 200, |b| b.count("berry") < 64)
        .unwrap();
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1200) {
        b.beats(1).unwrap();
    }
    let hunger = b.game.hunger_view();
    assert!(b.count("berry") > 32, "吃饱就停，不会一直吃");
    assert!(hunger.bar > 0);
}

#[test]
fn placing_the_last_one_refills_the_hand_from_the_bag() {
    let mut w = world(2026);
    let b = &mut w.bench;
    wear(b);
    install(b, UpgradeKind::Refill);
    b.hold("torch", 5).unwrap();
    let from = find(b, "torch");
    b.slots(
        Window::Inventory,
        &[op(Region::Player, KIND_QUICK, from, 5)],
    )
    .unwrap();
    b.until("进了主背包", |b| find(b, "torch") >= 9).unwrap();
    // 拿起整堆，右键在快捷栏空格放一个，剩下的放回去。
    let stash = find(b, "torch");
    let slot = (0..9).find(|&i| b.inv.inv.get(i).is_none()).unwrap();
    click(b, Region::Player, stash);
    let mut one = op(Region::Player, KIND_CLICK, slot, 0);
    one.button = 1;
    b.slots(Window::Inventory, &[one]).unwrap();
    click(b, Region::Player, stash);
    b.until("手边只剩一个", |b| {
        b.inv.inv.get(slot).is_some_and(|s| s.count == 1)
    })
    .unwrap();
    b.frame(FrameInput {
        slot_key: Some(slot),
        ..Default::default()
    });
    b.settle().unwrap();

    let pos = feet(b);
    look_down(b);
    right_click(b, pos);
    b.until("补上来了", |b| {
        b.inv.inv.get(slot).is_some_and(|s| s.count == 4)
    })
    .unwrap();
    assert_eq!(b.count("torch"), 4, "放下一个，其余一件不多不少");
}

#[test]
fn the_magnet_pulls_drops_that_were_out_of_reach() {
    let mut w = world(2026);
    let b = &mut w.bench;
    wear(b);
    b.hold("dirt", 3).unwrap();
    let slot = b.inv.selected as u8;
    throw(b, slot, 3).unwrap();
    b.beats(100).unwrap();
    assert_eq!(
        (b.count("dirt"), ground(b, "dirt")),
        (0, 3),
        "平着丢出够不着"
    );
    install(b, UpgradeKind::Magnet);
    b.beats_until("吸回背包", 200, |b| {
        (b.count("dirt"), ground(b, "dirt")) == (3, 0)
    })
    .unwrap();
}

#[test]
fn expedition_pack_keeps_its_storage_and_upgrade_after_reopening() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(2026);
    b.hold("pack_expedition", 1).unwrap();
    let from = find(&b, "pack_expedition");
    click(&mut b, Region::Player, from);
    click(&mut b, Region::Back, 0);
    b.until("远行背囊装上了", |b| b.inv.pack.len() == 24)
        .unwrap();
    install(&mut b, UpgradeKind::Pickup);
    b.close(&dir).unwrap();
    let mut b = Stepper::open(&dir, view()).unwrap();
    b.until("重开后背囊和升级都保留", |b| {
        b.inv.pack.len() == 24 && fitted(b) == [UpgradeKind::Pickup]
    })
    .unwrap();
}
