//! 底座熔炉接服务端：拆掉时内容不丢、存档重开后接着算，缺燃料时准星卡说得出。
//! 熔炼规则本身见 `crates/mw-actions/tests/furnace_rules.rs`。
use crate::kit::run_ms;
use crate::{view, world, World};
use mw_net_glue::{Stepper, Window};
use mw_play::Furnace;
use mw_player::{CellVec, Hit};
use mw_ui::slot_ops::{SlotOp, KIND_CLICK, KIND_QUICK};
use mw_ui::slots::Region;
use mw_world::{BlockPos, AIR};

const AT: [i32; 3] = [1, 0, -1];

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

/// 要 `n` 个 `item`，返回它所在的背包格。
fn take(b: &mut Stepper, item: &str, n: u32) -> usize {
    b.hold(item, n).unwrap();
    let id = b.items.id(item).unwrap();
    (0..36)
        .find(|&i| b.inv.inv.get(i).is_some_and(|s| s.item == id))
        .unwrap_or_else(|| panic!("背包里没有 {item}"))
}

fn window(at: BlockPos) -> Window {
    Window::Furnace([at.x, at.y, at.z])
}

/// 原料按住潜行点进输入格。
fn put_input(b: &mut Stepper, at: BlockPos, item: &str, n: u32) {
    let from = take(b, item, n);
    b.slots(window(at), &[op(Region::Player, KIND_QUICK, from, n)])
        .unwrap();
}

/// 燃料拿起来点进燃料格。
fn put_fuel(b: &mut Stepper, at: BlockPos, item: &str, n: u32) {
    let from = take(b, item, n);
    let ops = [
        op(Region::Player, KIND_CLICK, from, n),
        op(Region::Machine, KIND_CLICK, 2, n),
    ];
    b.slots(window(at), &ops).unwrap();
}

/// 服务端此刻的熔炉。
fn furnace(b: &mut Stepper, at: BlockPos) -> Furnace {
    b.sync(at).unwrap();
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    b.game.install_remote_furnace(at, &data).unwrap();
    let shared = b.game.furnace_at(at).expect("那里应是熔炉");
    let f = shared.read().unwrap().clone();
    f
}

/// 原料、燃料、成品三格：物品名和件数。
fn slots(b: &Stepper, f: &Furnace) -> [Option<(String, u32)>; 3] {
    [0, 2, 3].map(|i| {
        f.slot(i)
            .map(|s| (b.items.get(s.item).key.clone(), s.count))
    })
}

fn cell(item: &str, n: u32) -> Option<(String, u32)> {
    Some((item.to_string(), n))
}

#[test]
fn breaking_a_furnace_keeps_everything_that_was_inside() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(AT, "base:furnace").unwrap();
    let at = b.at(AT[0], AT[1], AT[2]);
    put_input(b, at, "copper_ore", 4);
    put_fuel(b, at, "coal", 3);
    // 熔出一块锭、烧掉一份煤。
    run_ms(b, 3_000);
    let f = furnace(b, at);
    assert_eq!(
        slots(b, &f),
        [
            cell("copper_ore", 3),
            cell("coal", 2),
            cell("copper_ingot", 1)
        ]
    );
    b.hold("iron_pick", 1).unwrap();
    b.aim([1.5, 0.5, -0.5]);
    b.dig(AT).unwrap();
    assert_eq!(b.game.block(at), Some(AIR));
    let total = |b: &Stepper, key: &str| {
        let id = b.items.id(key).unwrap();
        let loose = b.game.loose_items().filter(|d| d.item == id.0);
        b.count(key) + loose.map(|d| d.count).sum::<u32>()
    };
    b.beats_until("炉里的东西一件不少", 200, |b| {
        (
            total(b, "copper_ore"),
            total(b, "coal"),
            total(b, "copper_ingot"),
        ) == (3, 2, 1)
    })
    .unwrap();
    b.sync(at).unwrap();
    assert!(b.chest(at).unwrap().is_none(), "熔炉没了");
}

#[test]
fn contents_and_burn_are_the_same_after_a_reopen() {
    let World {
        bench: mut b,
        dir,
        _tmp,
    } = world(19);
    b.set(AT, "base:furnace").unwrap();
    let at = b.at(AT[0], AT[1], AT[2]);
    put_input(&mut b, at, "copper_ore", 2);
    put_fuel(&mut b, at, "coal", 1);
    run_ms(&mut b, 1_000);
    b.close(&dir).unwrap();

    let mut b = Stepper::open(&dir, view()).unwrap();
    let f = furnace(&mut b, at);
    assert_eq!(slots(&b, &f), [cell("copper_ore", 2), None, None]);
    assert_eq!((f.fuel_left_ms, f.progress_ms), (31_000, 1_000));
    assert_eq!(f.active_recipe.as_deref(), Some("smelt_copper"));
}

#[test]
fn the_look_card_of_a_paused_furnace_says_it_lacks_fuel() {
    let mut w = world(7);
    let b = &mut w.bench;
    b.set(AT, "base:furnace").unwrap();
    let at = b.at(AT[0], AT[1], AT[2]);
    put_input(b, at, "iron_ore", 1);
    put_fuel(b, at, "stick", 1);
    run_ms(b, 2_500);
    b.sync(at).unwrap();
    let hit = Hit {
        cell: CellVec::new(at.x, at.y, at.z),
        normal: CellVec::Y,
        distance: 1.0,
    };
    // 和桌面端一样：看一眼记下要问的格子，问服务端，装回来再画卡片。
    b.game.look_info(Some(hit), true).unwrap();
    assert_eq!(b.game.take_looked_chest(), Some(at));
    let data = b.chest(at).unwrap().expect("那里应是熔炉");
    b.game.install_looked_box(at, &data);
    let info = b.game.look_info(Some(hit), true).unwrap();
    assert!(
        info.lines.iter().any(|l| l.contains("缺少燃料")),
        "{:?}",
        info.lines
    );
}
