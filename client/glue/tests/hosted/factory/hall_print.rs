//! 放下终端，按图纸把整座厂房搭起来：创造模式直接铺，生存模式飞行机从工程仓运料（原单机用例，#3351）。
use super::flower_kit::page;
use super::raise_kit::{hear, open, send, UP};
use crate::creative;
use crate::kit::{fill, held};
use mw_crew::Order;
use mw_net_glue::Stepper;
use mw_world::{BlockId, BlockPos};
use std::collections::BTreeMap;

const PRINT: &str = "steel_hall";

/// 半空中放好炼钢终端。
fn terminal(b: &mut Stepper) -> BlockPos {
    b.set([2, UP, 0], "base:plant_terminal_steel").unwrap();
    b.beats(10).unwrap();
    let at = b.at(2, UP, 0);
    // 客户端要先收齐整座范围，预览才和服务端看到的一样。
    b.until("范围到齐", |b| {
        [0, 1].iter().all(|&turn| {
            let plan = b.game.hall_plan(at, PRINT, turn).unwrap();
            plan.cells.iter().all(|c| b.game.block(c.pos).is_some())
        })
    })
    .unwrap();
    // 出生点附近有高树，工位要抬到树冠以上，图上才没有天然挡着的格子。
    for turn in [0, 1] {
        let plan = b.game.hall_plan(at, PRINT, turn).unwrap();
        assert_eq!(plan.blocked, 0, "朝向 {turn} 不是空场地");
    }
    at
}

fn gaps(b: &Stepper, at: BlockPos, turn: u8) -> Vec<(BlockPos, BlockId)> {
    let plan = b.game.hall_plan(at, PRINT, turn).unwrap();
    plan.gaps().collect()
}

/// 图纸按钮只在厂房没成形或没有设备时出现。
fn assert_formed(b: &mut Stepper, at: BlockPos) {
    b.beats(200).unwrap();
    let shown = page(b, at).expect("终端应有页面");
    assert!(shown.actions.is_empty(), "{shown:?}");
}

#[test]
fn a_terminal_offers_its_prints_and_creative_mode_lays_one_out() {
    let mut high = open();
    let b = &mut high.bench;
    creative(b);
    let at = terminal(b);
    let shown = page(b, at).expect("终端应有页面");
    let keys: Vec<_> = shown.actions.iter().map(|a| a.key.as_ref()).collect();
    assert_eq!(keys, ["print_steel_hall", "print_works_hall"]);
    let cells = gaps(b, at, 1).len();
    assert!(cells > 1_000, "{cells}");
    assert!(b.game.request_hall(at, PRINT, 1));
    b.frame(Default::default());
    b.settle().unwrap();
    hear(b, 0, &format!("创造模式直接搭建，共 {cells} 格"), 100);
    hear(b, 0, "搭建完成", 200);
    b.until("方块到齐", |b| gaps(b, at, 1).is_empty()).unwrap();
    assert_formed(b, at);
    assert_eq!(gaps(b, at, 1).len(), 0);
}

#[test]
fn a_chest_in_the_way_stops_the_job_before_it_starts() {
    let mut high = open();
    let b = &mut high.bench;
    creative(b);
    let at = terminal(b);
    let corner = gaps(b, at, 0)[0].0;
    let line = format!(
        "/setblock {} {} {} base:chest",
        corner.x, corner.y, corner.z
    );
    let chest = b.block_id("base:chest");
    b.command(line, |b| b.game.block(corner) == Some(chest))
        .unwrap();
    let plan = b.game.hall_plan(at, PRINT, 0).unwrap();
    assert_eq!(plan.blocked, 1);
    let before = gaps(b, at, 0);
    assert!(b.game.request_hall(at, PRINT, 0));
    b.frame(Default::default());
    b.settle().unwrap();
    hear(b, 0, "有 1 格被挡住", 100);
    b.beats(40).unwrap();
    b.sync(at).unwrap();
    assert_eq!(gaps(b, at, 0), before, "一格也不放");
}

#[test]
fn drones_raise_the_hall_from_what_the_depot_holds() {
    let mut high = open();
    let b = &mut high.bench;
    let at = terminal(b);
    let depot = at.offset([0, 0, -5]);
    let stores = [depot, depot.offset([-2, 0, 0]), depot.offset([-4, 0, 0])];
    b.set([2, UP, -5], mw_crew::DEPOT_BLOCK).unwrap();
    // 工程仓装不下整座厂房，旁边再放两只箱子，飞行机一样会去取。
    b.set([0, UP, -5], "base:chest").unwrap();
    b.set([-2, UP, -5], "base:chest").unwrap();
    b.beats(10).unwrap();
    let mut need: BTreeMap<_, u32> = BTreeMap::new();
    for (_, block) in gaps(b, at, 0) {
        let item = b.game.bindings().item_of(block);
        *need.entry(item.expect("图上的方块都要有物品")).or_default() += 1;
    }
    let total: u32 = need.values().sum();
    // 工程仓第一格放施工机器人。
    fill(b, depot, mw_crew::BUILDER_ITEM, 1);
    let mut slot = 1;
    for (&item, &n) in &need {
        let key = b.items.get(item).key.clone();
        let mut left = n;
        while left > 0 {
            let take = left.min(b.items.max_stack(item));
            assert!(slot < 27 * stores.len(), "箱子不够装");
            fill(b, stores[slot / 27], &key, take);
            left -= take;
            slot += 1;
        }
    }
    send(
        b,
        at,
        Order::Raise {
            print: print_number(),
            turn: 0,
        },
    );
    hear(b, 0, &format!("已派飞行机搭建，共 {total} 格"), 100);
    hear(b, 0, "搭建完成", 12_000);
    b.until("方块到齐", |b| gaps(b, at, 0).is_empty()).unwrap();
    for store in stores {
        for &item in need.keys() {
            let key = b.items.get(item).key.clone();
            assert_eq!(held(b, store, &key), 0, "料应当正好用完：{key}");
        }
    }
    assert_formed(b, at);
}

/// 联机命令里传的图纸编号。
fn print_number() -> u8 {
    let mut all = mw_factory_host::hall_prints_of("base:plant_terminal_steel");
    all.find(|(_, p)| p.id == PRINT).unwrap().0
}
