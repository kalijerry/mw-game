//! 换产清洗：同一个釜换一种会留残料的产品，下一批要多花清洗时间；专釜专用不花。
mod common;
use common::*;
use mw_machine::*;
use std::collections::BTreeMap;
use std::sync::Arc;

const FEED: FluidId = 1;
const BASE: u64 = 2_000;
const WASH: u64 = 4_000;

fn recipe(id: u32) -> Recipe {
    Recipe {
        id,
        min_tier: 0,
        inputs: vec![],
        outputs: vec![],
        fluids: FluidIo {
            inputs: vec![(FEED, 100)],
            ..Default::default()
        },
        modes: vec![Mode {
            duration_ms: BASE,
            power: 20,
        }],
    }
}

/// 配方 1、2 会留残料，配方 3 不会。
fn reactor() -> Machine {
    let table = Arc::new(BTreeMap::from([(1, WASH), (2, WASH)]));
    let kettle = machine(3, 1, 0, 100)
        .with_tanks(&[4_000], &[])
        .with_flush(table);
    kettle.tanks_in[0]
        .write()
        .unwrap()
        .fill(FEED, 4_000)
        .unwrap();
    kettle
}

/// 排一批 `id`，返回这批实际要跑多久。
fn batch_ms(kettle: &mut Machine, id: u32, now: &mut u64) -> u64 {
    let mut f = Factory::new(plant(1_000));
    kettle.set_order(recipe(id), 1, 0).unwrap();
    let at = f.plant.add_machine(kettle.clone());
    f.tick_to(1).unwrap();
    let ms = f.plant.machine(at).capture().batches[0].mode.duration_ms;
    *now += ms;
    f.tick_to(ms + 1_000).unwrap();
    *kettle = f.plant.machine(at).clone();
    ms
}

#[test]
fn switching_product_costs_a_wash_and_staying_does_not() {
    let (mut kettle, mut now) = (reactor(), 0);
    let ms: Vec<u64> = [1, 1, 2, 3, 2, 1]
        .into_iter()
        .map(|id| batch_ms(&mut kettle, id, &mut now))
        .collect();
    // 第一批是新釜；不留残料的配方 3 不洗、也不改变釜里记着的是什么。
    assert_eq!(ms, [BASE, BASE, BASE + WASH, BASE, BASE, BASE + WASH]);
}

#[test]
fn the_residue_survives_saving() {
    let (mut kettle, mut now) = (reactor(), 0);
    batch_ms(&mut kettle, 1, &mut now);
    let saved = kettle.capture();
    let mut loaded = reactor();
    loaded.restore(saved);
    assert_eq!(batch_ms(&mut loaded, 2, &mut now), BASE + WASH);
}
