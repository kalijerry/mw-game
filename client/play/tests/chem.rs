#![cfg(feature = "factory")]
//! 抽水机放进场地，接上发电机后自己出水：只有脚下是水田才出，出多少由田的规则定。

use mw_factory_host::FactoryState;
use mw_fluidfield::FieldMap;
use mw_play::Containers;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, World, AIR};
use mw_worldgen::LatticeFields;

const SEED: i64 = 1;

/// 找一个抽水机位置：脚下田的流体满足 `want`，并且左右一格内不跨田。
fn column_where(want: impl Fn(Option<&str>) -> bool) -> BlockPos {
    let map = LatticeFields::new(SEED);
    for x in -3000i32..3000 {
        let id = |dx: i32| {
            map.field_at(i64::from(x + dx), 1)
                .map(|f| (f.id, f.fluid.to_string()))
        };
        let here = id(0);
        if (-1..=1).all(|dx| id(dx).map(|t| t.0) == here.as_ref().map(|t| t.0))
            && want(here.as_ref().map(|t| t.1.as_str()))
        {
            return BlockPos::new(coord(x), 1, 1);
        }
    }
    panic!("没有合适的位置");
}

/// 摆好发电机、线缆和抽水机，点燃发电机，走 1600 步、每步 16 毫秒，返回出口槽里的水量。
fn pumped_at(pump: BlockPos) -> u32 {
    let reg = mw_play::default_blocks().unwrap();
    let (items, recipes) = mw_play::default_items().unwrap();
    let (mut factory, _) = FactoryState::open(&reg, items, &recipes, SEED, None).unwrap();
    let mut chests = Containers::new(&reg, 64);
    let parts = [
        (pump.offset([-1, -1, 0]), "base:generator"),
        (pump.offset([0, -1, 0]), "base:cable"),
        (pump.offset([1, -1, 0]), "base:cable"),
        (pump, "base:water_pump_t1"),
    ];
    let mut world = World::new();
    for (at, _) in parts {
        world.insert_chunk(at.chunk(), Chunk::filled(AIR));
    }
    world.drain_events();
    for (at, name) in parts {
        world.set_block(at, reg.lookup(name).expect(name));
    }
    let events = world.drain_events();
    factory.on_events(&world, &events, &mut chests);
    factory.advance(80).unwrap();
    assert!(factory.industry.add_fuel(parts[0].0, "coal", 20) > 0);
    for _ in 0..1_600 {
        factory.advance(16).unwrap();
    }
    factory
        .industry
        .with_machine(pump, |m| m.tanks_out[0].read().unwrap().amount())
        .unwrap()
}

#[test]
fn a_pump_over_a_water_field_fills_its_tank_by_the_field_rate() {
    // 25 秒游戏时间，两个半周期；每周期出田的基础产率上下（储量只降一点）。
    let water = pumped_at(column_where(|f| f == Some("water")));
    assert!(water >= 800, "水田上的抽水机应当出水，现在 {water} 毫升");
    assert!(water <= 4_000, "出口槽只有 4000 毫升");
}

#[test]
fn a_pump_over_no_field_or_another_fluid_runs_dry() {
    assert_eq!(pumped_at(column_where(|f| f != Some("water"))), 0);
    let other = column_where(|f| f.is_some_and(|f| f != "water"));
    assert_eq!(pumped_at(other), 0);
}
