//! 一键搭建：按搭建清单把缺的格子铺上，结构随即成形（原单机用例，#3351）。
use super::machine_kit::contents;
use super::raise_kit::{hear, open, send, UP};
use crate::creative;
use crate::kit::{fill, held};
use mw_crew::Order;
use mw_net::{Carried, GearOp, VaultOp};
use mw_net_glue::Stepper;
use mw_play::{CellState, PlanSheet};
use mw_world::{BlockPos, BlockRegistry};

const CONTROLLER: &str = "base:incinerator_large_controller_t3";

/// 半空中放好焚烧炉控制器。
fn controller(b: &mut Stepper) -> BlockPos {
    b.set([0, UP, 0], CONTROLLER).unwrap();
    b.beats(30).unwrap();
    b.at(0, UP, 0)
}

fn sheet(b: &mut Stepper, at: BlockPos) -> PlanSheet {
    let data = contents(b, at);
    let id = |name: &str| b.game.registry().lookup(name);
    PlanSheet::decode(&data, id).expect("未成形的控制器应给出清单")
}

/// 清单里还差的格数。
fn missing(b: &mut Stepper, at: BlockPos) -> usize {
    let cells = sheet(b, at).cells;
    cells.iter().filter(|c| c.1 != CellState::Present).count()
}

/// 清单里唯一要用的物品和件数。
fn need(b: &mut Stepper, at: BlockPos) -> Vec<(String, u32)> {
    let need = sheet(b, at).need;
    need.into_iter()
        .map(|(block, n)| {
            let item = b.game.bindings().item_of(block).expect("要有对应物品");
            (b.items.get(item).key.clone(), n)
        })
        .collect()
}

/// 结构成形后控制器不再是待搭建的控制器。
fn assert_formed(b: &mut Stepper, at: BlockPos) {
    b.beats(30).unwrap();
    let from = b.net.told.len();
    send(b, at, Order::Build);
    hear(b, from, "这里没有待搭建的控制器", 100);
}

#[test]
fn a_multiblock_is_filled_in_over_several_frames() {
    let mut high = open();
    let b = &mut high.bench;
    creative(b);
    let at = controller(b);
    let cells = missing(b, at);
    assert!(cells > 0);
    send(b, at, Order::Build);
    assert_eq!(missing(b, at), cells);
    hear(b, 0, &format!("创造模式直接搭建，共 {cells} 格"), 100);
    hear(b, 0, "搭建完成", 200);
    assert_formed(b, at);
}

#[test]
fn drones_haul_materials_from_the_depot_in_batches() {
    let mut high = open();
    let b = &mut high.bench;
    let at = controller(b);
    b.set([0, UP, -5], mw_crew::DEPOT_BLOCK).unwrap();
    b.beats(10).unwrap();
    let depot = b.at(0, UP, -5);
    fill(b, depot, mw_crew::BUILDER_ITEM, 1);
    let count = missing(b, at);
    let need = need(b, at);
    for (key, n) in &need {
        fill(b, depot, key, *n);
    }
    send(b, at, Order::Build);
    b.beats(2).unwrap();
    assert_eq!(missing(b, at), count, "不是瞬间完成");
    hear(b, 0, &format!("已派飞行机搭建，共 {count} 格"), 100);
    hear(b, 0, "搭建完成", 6_000);
    for (key, _) in &need {
        assert_eq!(held(b, depot, key), 0, "{key}");
    }
    assert_formed(b, at);
}

/// 主背包里第一格 `key` 的格号。
fn slot_of(b: &Stepper, key: &str) -> u16 {
    let item = b.items.id(key).expect(key);
    let slots = b.inv.inv.slots();
    let at = slots.iter().position(|s| s.is_some_and(|s| s.item == item));
    at.unwrap_or_else(|| panic!("背包里没有 {key}")) as u16
}

#[test]
fn drones_take_from_the_vault_and_report_what_is_missing() {
    let mut high = open();
    let b = &mut high.bench;
    let at = controller(b);
    b.set([0, UP, -5], mw_crew::DEPOT_BLOCK).unwrap();
    b.set([-3, UP, -5], "base:vault_rack").unwrap();
    b.set([-2, UP, -5], "base:vault_line_light").unwrap();
    b.set([-1, UP, -5], "base:vault_term").unwrap();
    b.beats(20).unwrap();
    let (rack, term) = (b.at(-3, UP, -5), b.at(-1, UP, -5));
    let depot = b.at(0, UP, -5);
    fill(b, depot, mw_crew::BUILDER_ITEM, 1);
    b.hold("vault_disk_2", 1).unwrap();
    let insert = GearOp::RackInsert {
        slot: slot_of(b, "vault_disk_2"),
        bay: 0,
        disk: Carried::default(),
    };
    b.vault_op(rack, VaultOp::Gear(insert)).unwrap();
    b.until("盘离手", |b| b.count("vault_disk_2") == 0).unwrap();

    let count = missing(b, at);
    let need = need(b, at);
    send(b, at, Order::Build);
    b.beats(100).unwrap();
    assert_eq!(missing(b, at), count, "没料不施工");
    hear(b, 0, "缺料暂停", 100);
    let notice = b.net.told.iter().find(|t| t.contains("缺料暂停"));
    let notice = notice.unwrap().clone();
    // 公告只列前三种；全部件数由清单对总格数。
    for (key, n) in need.iter().take(3) {
        let name = b.items.get(b.items.id(key).unwrap()).name.clone();
        assert!(notice.contains(&format!("{name}×{n}")), "{notice}");
    }
    assert_eq!(need.iter().map(|m| m.1 as usize).sum::<usize>(), count);

    for (key, n) in &need {
        b.hold(key, *n).unwrap();
        let put = VaultOp::Put {
            slot: slot_of(b, key),
            item: key.clone(),
            qty: *n,
        };
        b.vault_op(term, put).unwrap();
        b.until("存完离手", |b| b.count(key) == 0).unwrap();
    }
    hear(b, 0, "搭建完成", 6_000);
    let view = b.vault(term, None).unwrap().expect("终端在线");
    assert_eq!(view.lines.iter().map(|l| l.count).sum::<u64>(), 0);
    assert_formed(b, at);
}
