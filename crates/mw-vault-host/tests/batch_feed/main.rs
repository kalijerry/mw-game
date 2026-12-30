//! 库网整单送料集成测试：超 9 种料含流体工艺卡、单供料口双机并行分单与副产物回收。

mod atomic_reclaim;
mod blocking_feed;
mod rig;

use self::rig::{setup, Rig, M1, M2, PORT, TERM};
use mw_items::ItemRegistry;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::{card_of_with, written_card_with, DraftNames, GearOp, PatternDraft, VaultOp};

fn ten_item_keys(items: &ItemRegistry) -> Vec<String> {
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
    .into_iter()
    .filter(|k| items.id(k).is_some())
    .take(10)
    .map(str::to_owned)
    .collect()
}

#[test]
fn extended_card_wire_round_trip_and_dual_machine_parallel_with_byproducts() {
    let mut rig = setup();
    let input_keys = ten_item_keys(&rig.items);
    assert_eq!(input_keys.len(), 10);
    let out_item = rig.items.id("iron_plate").unwrap().0;
    let extra_item = rig.items.id("bucket").unwrap().0;
    let byproduct = rig.items.id("copper_plate").unwrap().0;
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let hydrogen = rig.state.industry.shop.fluid_id("hydrogen").unwrap();
    let oxygen = rig.state.industry.shop.fluid_id("oxygen").unwrap();

    // 1. 超过 9 种料 + 流体的 DraftNames 编解码（tag 17）。
    let mut draft_names = DraftNames {
        processing: true,
        ..DraftNames::default()
    };
    for (i, k) in input_keys.iter().take(9).enumerate() {
        draft_names.inputs[i] = Some((k.clone(), 1));
    }
    draft_names.extra_inputs.push((input_keys[9].clone(), 2));
    draft_names.outputs[0] = Some(("iron_plate".into(), 1));
    draft_names.fluid_inputs.push(("water".into(), 500));
    draft_names.fluid_outputs.push(("hydrogen".into(), 400));
    let op = VaultOp::Gear(GearOp::CardWrite {
        draft: Box::new(draft_names),
        blank: Some(0),
    });
    assert_eq!(VaultOp::decode(&op.encode()).unwrap(), op);

    // 2. 传统 <=9 格无流体草稿仍走旧编码，往返一致。
    let legacy = VaultOp::Gear(GearOp::CardWrite {
        draft: Box::new(DraftNames {
            processing: false,
            inputs: std::array::from_fn(|i| (i == 0).then(|| ("plank".into(), 1))),
            ..DraftNames::default()
        }),
        blank: None,
    });
    assert_eq!(VaultOp::decode(&legacy.encode()).unwrap(), legacy);

    // 3. 写出 10 种物品 + 流体输入的工艺卡并插入供料口。
    let mut draft = PatternDraft {
        processing: true,
        ..PatternDraft::default()
    };
    for (i, k) in input_keys.iter().take(9).enumerate() {
        draft.inputs[i] = Some((rig.items.id(k).unwrap().0, 1));
    }
    draft
        .extra_inputs
        .push((rig.items.id(&input_keys[9]).unwrap().0, 2));
    draft.outputs[0] = Some((out_item, 1));
    draft.fluid_inputs.push(("water".into(), 500));
    draft.fluid_outputs.push(("hydrogen".into(), 400));

    let fluid_lookup = |k: &str| rig.state.industry.shop.fluid_id(k);
    let card = card_of_with(&rig.recipes, &draft, &fluid_lookup).unwrap();
    assert_eq!(card.inputs.len(), 11);
    let stack = written_card_with(&rig.items, &rig.recipes, &draft, &fluid_lookup).unwrap();
    assert!(rig
        .net
        .card_insert(PORT, 0, stack, &rig.items, &rig.world, &rig.reg));

    // 4. 缺流体时计划不能确认，且物品行不混入流体编号。
    for k in &input_keys {
        let id = rig.items.id(k).unwrap().0;
        let qty = if k == &input_keys[9] { 8 } else { 4 };
        assert_eq!(
            rig.net
                .stock(TERM)
                .unwrap()
                .insert(Medium::Item, id, qty)
                .rest,
            0
        );
    }
    let missing_plan = rig
        .net
        .plan_order(TERM, out_item, 4, &rig.items, Some(&rig.state))
        .unwrap();
    assert!(!missing_plan.ready, "缺水不能确认");
    assert!(
        !missing_plan
            .rows
            .iter()
            .any(|r| r.item == water && r.missing > 0),
        "流体缺口不能混进物品行"
    );

    // 5. 补足流体后下 4 批：供料口挨着两台机器，两台必须同时拿到整批料。
    assert_eq!(
        rig.net
            .stock(TERM)
            .unwrap()
            .insert(Medium::Fluid, water, 2_000)
            .rest,
        0
    );
    assert!(
        rig.net
            .plan_order(TERM, out_item, 4, &rig.items, Some(&rig.state))
            .unwrap()
            .ready
    );
    assert!(rig
        .net
        .start_order(TERM, out_item, 4, &rig.items, Some(&rig.state)));
    for _ in 0..5 {
        for _ in 0..3 {
            rig.net
                .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
        }
    }
    for pos in [M1, M2] {
        let item_count: u32 = rig
            .state
            .industry
            .read_machine(pos, |m| m.input.items().iter().map(|i| i.1).sum())
            .unwrap();
        assert_eq!(item_count, 11, "{pos:?} 应整批收到 10 种物品共 11 件");
        let tank_ml: u32 = rig
            .state
            .industry
            .read_machine(pos, |m| {
                m.tanks_in[0]
                    .read()
                    .unwrap()
                    .contents()
                    .filter(|&(f, _)| f == water)
                    .map_or(0, |(_, ml)| ml)
            })
            .unwrap();
        assert_eq!(tank_ml, 500, "{pos:?} 应整批收到 500 mL 水");
    }

    // 6. 两轮模拟出货：每批除主产物与氢气外，还放进卡上没写的副产物、空桶和氧气。
    let factory_item = |rig: &Rig, key: u32| {
        let name = &rig.items.get(mw_items::ItemId(key)).key;
        rig.state.industry.items().id(name).unwrap().0
    };
    let (f_out, f_bucket, f_byprod) = (
        factory_item(&rig, out_item),
        factory_item(&rig, extra_item),
        factory_item(&rig, byproduct),
    );
    for _round in 0..2 {
        for pos in [M1, M2] {
            rig.state
                .industry
                .with_machine(pos, |m| {
                    let held = m.input.items();
                    for (k, n) in held {
                        m.input.extract(k, n);
                    }
                    m.tanks_in[0].write().unwrap().drain(u32::MAX);
                    m.output.insert(f_out, 1);
                    m.output.insert(f_bucket, 1);
                    m.output.insert(f_byprod, 1);
                    m.tanks_out[0].write().unwrap().fill(hydrogen, 400).unwrap();
                    m.tanks_out[1].write().unwrap().fill(oxygen, 100).unwrap();
                })
                .unwrap();
        }
        for _ in 0..3 {
            rig.net
                .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
        }
    }

    let stock = rig.net.stock(TERM).unwrap();
    assert_eq!(stock.total(Medium::Item, out_item), 4);
    assert_eq!(stock.total(Medium::Item, extra_item), 4);
    assert_eq!(stock.total(Medium::Item, byproduct), 4);
    assert_eq!(stock.total(Medium::Fluid, hydrogen), 1_600);
    assert_eq!(stock.total(Medium::Fluid, oxygen), 400);
    assert_eq!(stock.total(Medium::Fluid, water), 0);
    for k in &input_keys {
        assert_eq!(
            stock.total(Medium::Item, rig.items.id(k).unwrap().0),
            0,
            "原料 {k} 应全部耗尽"
        );
    }
    for pos in [M1, M2] {
        let left_items = rig
            .state
            .industry
            .read_machine(pos, |m| m.output.items())
            .unwrap();
        let left_fluids: u32 = rig
            .state
            .industry
            .read_machine(pos, |m| {
                m.tanks_out.iter().map(|t| t.read().unwrap().amount()).sum()
            })
            .unwrap();
        assert!(left_items.is_empty(), "{pos:?} 出料格应清空");
        assert_eq!(left_fluids, 0, "{pos:?} 输出罐应清空");
    }
}
