//! 供料口阻塞模式按目标输入仓、输入罐的实际占用决定是否整批送料。

use super::rig::{setup, Rig, M1, M2, PORT, TERM};
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::{written_card_with, OrderState, PatternDraft};
use mw_world::BlockPos;

#[test]
fn occupied_inputs_hold_reserved_batches_until_the_port_allows_feeding() {
    let mut rig = setup();
    let iron = rig.items.id("iron_ingot").unwrap().0;
    let factory_iron = rig.state.industry.items().id("iron_ingot").unwrap().0;
    let plate = rig.items.id("iron_plate").unwrap().0;
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let draft = PatternDraft {
        processing: true,
        inputs: std::array::from_fn(|i| (i == 0).then_some((iron, 2))),
        outputs: std::array::from_fn(|i| (i == 0).then_some((plate, 1))),
        fluid_inputs: vec![("water".into(), 500)],
        ..PatternDraft::default()
    };
    let lookup = |name: &str| rig.state.industry.shop.fluid_id(name);
    let card = written_card_with(&rig.items, &rig.recipes, &draft, &lookup).unwrap();
    assert!(rig
        .net
        .card_insert(PORT, 0, card, &rig.items, &rig.world, &rig.reg));
    assert!(rig.net.set_feed_blocking(PORT, true, &rig.world, &rig.reg));

    rig.state
        .industry
        .with_machine(M1, |m| {
            m.tanks_in[0].write().unwrap().fill(water, 100).unwrap();
        })
        .unwrap();
    rig.state
        .industry
        .with_machine(M2, |m| {
            m.input.insert(factory_iron, 1);
        })
        .unwrap();
    let mut stock = rig.net.stock(TERM).unwrap();
    assert_eq!(stock.insert(Medium::Item, iron, 4).rest, 0);
    assert_eq!(stock.insert(Medium::Fluid, water, 1_000).rest, 0);

    assert!(rig
        .net
        .start_order(TERM, plate, 2, &rig.items, Some(&rig.state)));
    let tick = |rig: &mut Rig| {
        for _ in 0..4 {
            rig.net
                .tick_orders(Some(&mut rig.state), &rig.world, &rig.items, 100);
        }
    };
    let inputs = |rig: &Rig, pos: BlockPos| {
        rig.state
            .industry
            .read_machine(pos, |m| {
                (
                    m.input.count(factory_iron),
                    m.tanks_in[0].read().unwrap().amount(),
                )
            })
            .unwrap()
    };

    tick(&mut rig);
    assert_eq!(inputs(&rig, M1), (0, 100));
    assert_eq!(inputs(&rig, M2), (1, 0));
    let orders = rig
        .net
        .orders_view(TERM, &rig.items, &rig.world, Some(&mut rig.state));
    assert!(matches!(orders[0].state, OrderState::MachineBusy));

    rig.state
        .industry
        .with_machine(M1, |m| {
            m.tanks_in[0].write().unwrap().drain(100);
        })
        .unwrap();
    tick(&mut rig);
    assert_eq!(inputs(&rig, M1), (2, 500));
    assert_eq!(inputs(&rig, M2), (1, 0));

    assert!(rig.net.set_feed_blocking(PORT, false, &rig.world, &rig.reg));
    tick(&mut rig);
    assert_eq!(inputs(&rig, M1), (2, 500));
    assert_eq!(inputs(&rig, M2), (3, 500));
}
