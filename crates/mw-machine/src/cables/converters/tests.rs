//! 摆放决定电网：谐波降容、换流站要滤波组、长交流母线降容而直流线不降。

use super::super::BusBlock;
use super::*;
use mw_power::cooling::Cooler;
use mw_world::{Chunk, World, AIR};

const CABLE: BlockId = BlockId(1);
const CABINET: BlockId = BlockId(2);
const FILTER: BlockId = BlockId(3);
const AC: BlockId = BlockId(4);
const DC: BlockId = BlockId(5);
const STATION: BlockId = BlockId(6);
const TERMINAL: BlockId = BlockId(7);

fn map(blocks: &[(BlockPos, BlockId)]) -> CableMap {
    let mut map = CableMap::default();
    let kind = crate::cables::CableKind {
        rated_tier: 3,
        capacity: 900,
    };
    map.register(CABLE, kind);
    map.register_converter(
        CABINET,
        ConverterBlock::Cabinet(Converter::RectifierSilicon),
    );
    map.register_converter(FILTER, ConverterBlock::Filter);
    let line = BusBlock::Line {
        capacity: 3000,
        relay: true,
    };
    map.register_bus(AC, line);
    map.register_bus(DC, BusBlock::Direct { capacity: 30_000 });
    map.register_bus(STATION, BusBlock::Station { tier: 3 });
    map.register_bus(TERMINAL, BusBlock::Terminal { tier: 3 });
    let mut world = World::new();
    for &(pos, _) in blocks {
        if world.chunk(pos.chunk()).is_none() {
            world.insert_chunk(pos.chunk(), Chunk::filled(AIR));
        }
    }
    world.drain_events();
    for &(pos, block) in blocks {
        world.set_block(pos, block);
    }
    let events = world.drain_events();
    map.apply(&world, &events);
    map
}

fn capacities(map: &CableMap, wanted: impl Fn(LinkKind) -> bool) -> Vec<u64> {
    let net = map.network(&[]);
    net.links
        .iter()
        .filter(|l| wanted(l.kind))
        .map(|l| l.capacity)
        .collect()
}

fn at(x: i16, y: i16, z: i16) -> BlockPos {
    BlockPos::new(x.into(), y.into(), z.into())
}

#[test]
fn an_unfiltered_cabinet_derates_the_whole_cable_net_until_a_filter_is_added() {
    let mut blocks: Vec<_> = (0..4).map(|x| (at(x, 1, 0), CABLE)).collect();
    blocks.push((at(0, 1, 1), CABINET));
    let cable = |k| matches!(k, LinkKind::Cable { .. });
    assert_eq!(capacities(&map(&blocks), cable), [810, 810, 810]);
    blocks.push((at(0, 1, 2), FILTER));
    assert_eq!(capacities(&map(&blocks), cable), [900, 900, 900]);
}

#[test]
fn a_station_needs_a_filter_to_reach_the_direct_current_line() {
    let mut blocks = vec![
        (at(0, 1, 0), CABLE),
        (at(1, 1, 0), STATION),
        (at(2, 1, 0), DC),
        (at(3, 1, 0), DC),
    ];
    let station = |k| matches!(k, LinkKind::Terminal { .. });
    assert!(capacities(&map(&blocks), station).is_empty());
    blocks.push((at(1, 1, 1), FILTER));
    assert_eq!(capacities(&map(&blocks), station), [2160]);
}

#[test]
fn a_long_alternating_run_loses_capacity_and_a_direct_one_does_not() {
    let run = |block| {
        let blocks: Vec<_> = (0..1024).map(|x| (at(x, 1, 0), block)).collect();
        let cable = |k| matches!(k, LinkKind::Cable { .. });
        capacities(&map(&blocks), cable)[0]
    };
    assert_eq!(run(AC), 1500);
    assert_eq!(run(DC), 30_000);
    let short: Vec<_> = (0..16).map(|x| (at(x, 1, 0), AC)).collect();
    let cable = |k| matches!(k, LinkKind::Cable { .. });
    assert_eq!(capacities(&map(&short), cable)[0], 3000);
}

#[test]
fn a_long_run_says_how_much_it_still_carries_unless_the_rule_is_off() {
    let blocks: Vec<_> = (0..1024).map(|x| (at(x, 1, 0), AC)).collect();
    let mut long = map(&blocks);
    let run = long.long_bus_run(at(5, 1, 0)).unwrap();
    assert_eq!((run.length, run.capacity, run.rated), (1024, 1500, 3000));
    long.set_flat_busbars(true);
    assert!(long.long_bus_run(at(5, 1, 0)).is_none());
    let cable = |k| matches!(k, LinkKind::Cable { .. });
    assert_eq!(capacities(&long, cable)[0], 3000);
}

#[test]
fn one_cabinet_over_many_loads_saves_more_once_coolers_are_fitted() {
    const CELL: BlockId = BlockId(8);
    const AIR_COOLER: BlockId = BlockId(9);
    const WATER_COOLER: BlockId = BlockId(10);
    const PIPE: BlockId = BlockId(11);
    let demands = |blocks: &[(BlockPos, BlockId)]| {
        let mut m = map(&[]);
        m.register_converter(
            CABINET,
            ConverterBlock::Cabinet(Converter::RectifierCarbide),
        );
        m.register_converter(CELL, ConverterBlock::Load(LoadClass::Electrolysis));
        m.register_converter(AIR_COOLER, ConverterBlock::Cooler(Cooler::Air));
        m.register_converter(WATER_COOLER, ConverterBlock::Cooler(Cooler::Water));
        m.register_converter(PIPE, ConverterBlock::Pipe);
        for &(pos, block) in blocks {
            m.converters.set(pos, block);
        }
        m.converters.demands().map(|(_, p)| p).collect::<Vec<_>>()
    };
    let mut blocks = vec![
        (at(1, 1, 1), CABINET),
        (at(0, 1, 1), CELL),
        (at(2, 1, 1), CELL),
        (at(1, 1, 0), CELL),
        (at(1, 1, 2), CELL),
    ];
    assert_eq!(demands(&blocks), [900; 4]);
    blocks.push((at(1, 0, 1), WATER_COOLER));
    assert_eq!(demands(&blocks), [900; 4], "没接水管的水冷不算");
    blocks.push((at(2, 0, 1), PIPE));
    assert_eq!(demands(&blocks), [800; 4]);
    blocks.truncate(5);
    blocks.push((at(1, 2, 1), AIR_COOLER));
    assert_eq!(demands(&blocks), [850; 4]);
}
