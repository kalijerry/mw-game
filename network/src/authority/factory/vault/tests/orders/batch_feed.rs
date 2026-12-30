//! 联机服务端整单送料：超 9 种料含流体扩展写卡、单供料口双机并行分单与副产物/容器全回库。

use super::rig::{at, Line, RACK};
use super::*;
use mw_coord::Coord;
use mw_vault_host::{disk_stack, OrderState, RemotePage};

const EXTRA_PORT: [Coord; 3] = [1, 1, 3];
const M1: [Coord; 3] = [0, 1, 3];
const M2: [Coord; 3] = [1, 1, 4];

fn ten_items() -> [&'static str; 10] {
    [
        "iron_ingot",
        "copper_ingot",
        "iron_rod",
        "plank",
        "stick",
        "coal",
        "stone",
        "sand",
        "dirt",
        "cobble",
    ]
}

#[test]
fn server_dual_machine_fluid_batch_runs_parallel_and_reclaims_byproducts() {
    let mut line = Line::new(super::stick);
    let fdisk = mw_vault_host::disk_for("vault_disk_fluid_4").unwrap();
    let fdisk = disk_stack(&line.items, &fdisk).unwrap();
    let mut store = line.host.vault_apply(
        RACK,
        &VaultOp::Gear(GearOp::RackInsert {
            slot: 0,
            bay: 1,
            disk: Carried::of(&line.items, fdisk),
        }),
    );
    assert!(store, "插入流体盘");

    line.set([2, 1, 3], "base:air");
    line.set(EXTRA_PORT, "base:vault_port_feed");
    line.set(M1, "base:refinery_vacuum_tower_t4");
    line.set(M2, "base:refinery_vacuum_tower_t4");
    line.set([1, 1, 2], "base:vault_line_light");
    line.run(5);

    // 经 GearOp::CardWrite（扩展 tag 17）写出 10 种料 + 流体工艺卡并装进供料口。
    let mut draft = DraftNames {
        processing: true,
        ..DraftNames::default()
    };
    let keys = ten_items();
    for (i, k) in keys.iter().take(9).enumerate() {
        draft.inputs[i] = Some(((*k).into(), 1));
    }
    draft.extra_inputs.push((keys[9].into(), 2));
    draft.outputs[0] = Some(("iron_plate".into(), 1));
    draft.fluid_inputs.push(("water".into(), 500));
    draft.fluid_outputs.push(("hydrogen".into(), 400));
    let write = GearOp::CardWrite {
        draft: Box::new(draft),
        blank: Some(0),
    };
    let wire = VaultOp::decode(&VaultOp::Gear(write.clone()).encode()).unwrap();
    let VaultOp::Gear(write) = wire else {
        panic!("应解码为 GearOp");
    };
    let bag = line
        .host
        .vault_gear_bag(super::rig::ORDERS, &write)
        .expect("服务端应写出含流体超九料加工卡");
    assert_eq!(bag.give.len(), 1);
    let card = bag.give[0].clone();
    assert_eq!(card.item, "vault_rcard_proc");
    assert!(line.host.vault_apply(
        EXTRA_PORT,
        &VaultOp::Gear(GearOp::CardInsert {
            provider: EXTRA_PORT,
            card: 0,
            slot: 0,
            stack: card,
        }),
    ));

    // 回读供料口页面：流体登记名应已解析为 water / hydrogen，且输入物品为 10 项。
    let page = line.host.vault_view(EXTRA_PORT, None).unwrap().page;
    let Some(RemotePage::Provider { group, .. }) = page else {
        panic!("应返回单台供料口窗口");
    };
    let shown = group.cards[0].as_ref().expect("槽 0 有卡");
    assert_eq!(shown.inputs.len(), 10);
    assert_eq!(shown.fluid_inputs, vec![("water".into(), 500)]);
    assert_eq!(shown.fluid_outputs, vec![("hydrogen".into(), 400)]);

    // 备齐 4 批原料与 2000 mL 水。
    for (i, k) in keys.iter().enumerate() {
        line.put(k, if i == 9 { 8 } else { 4 });
    }
    let water = line.host.state.industry.shop.fluid_id("water").unwrap();
    let hydrogen = line.host.state.industry.shop.fluid_id("hydrogen").unwrap();
    let oxygen = line.host.state.industry.shop.fluid_id("oxygen").unwrap();
    let tank = [1, 2, 2];
    line.set(tank, "base:tank");
    let port_in = [1, 2, 1];
    line.set([1, 2, 0], "base:vault_line_light");
    line.set(port_in, "base:vault_port_in");
    line.run(2);
    line.host
        .state
        .tanks
        .tank_at(&line.host.mirror, at(tank))
        .unwrap()
        .write()
        .unwrap()
        .fill(water, 2_000)
        .unwrap();
    line.run(20);
    store = line
        .view(None)
        .lines
        .iter()
        .any(|l| l.fluid && l.key.ends_with(":water") && l.count == 2_000);
    assert!(store, "水应已通过导入口入库");

    assert!(line.start("iron_plate", 4));
    line.run(10);
    for pos in [M1, M2] {
        let items = line
            .host
            .state
            .industry
            .read_machine(at(pos), |m| m.input.items())
            .unwrap();
        let count: u32 = items.iter().map(|i| i.1).sum();
        assert_eq!(count, 11, "{pos:?} 应同时拿到 11 件物品，实际={items:?}");
        let ml = line
            .host
            .state
            .industry
            .read_machine(at(pos), |m| m.tanks_in[0].read().unwrap().amount())
            .unwrap();
        assert_eq!(ml, 500, "{pos:?} 应同时拿到 500 mL 水");
    }

    let fid = |line: &Line, k: &str| line.host.state.industry.items().id(k).unwrap().0;
    let (f_gear, f_bucket, f_plate) = (
        fid(&line, "iron_plate"),
        fid(&line, "bucket"),
        fid(&line, "copper_plate"),
    );
    for _round in 0..2 {
        for pos in [M1, M2] {
            line.host
                .state
                .industry
                .with_machine(at(pos), |m| {
                    let held = m.input.items();
                    for (k, n) in held {
                        m.input.extract(k, n);
                    }
                    m.tanks_in[0].write().unwrap().drain(u32::MAX);
                    m.output.insert(f_gear, 1);
                    m.output.insert(f_bucket, 1);
                    m.output.insert(f_plate, 1);
                    m.tanks_out[0].write().unwrap().fill(hydrogen, 400).unwrap();
                    m.tanks_out[1].write().unwrap().fill(oxygen, 100).unwrap();
                })
                .unwrap();
        }
        line.run(5);
    }

    assert_eq!(line.orders()[0].state, OrderState::Done);
    assert_eq!(line.stored("iron_plate"), 4);
    assert_eq!(line.stored("bucket"), 4);
    assert_eq!(line.stored("copper_plate"), 4);
    let view = line.view(None);
    let fluid_sum = |suffix: &str| -> u64 {
        view.lines
            .iter()
            .filter(|l| l.fluid && l.key.ends_with(suffix))
            .map(|l| l.count)
            .sum()
    };
    assert_eq!(fluid_sum(":hydrogen"), 1_600);
    assert_eq!(fluid_sum(":oxygen"), 400);
    assert_eq!(fluid_sum(":water"), 0);
}
