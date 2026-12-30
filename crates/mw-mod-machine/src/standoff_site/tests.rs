//! `StandoffSite`、`ClimateSite` 与 `HeatLinkSite` 区块载入筛选回归测试。

use super::StandoffSite;
use crate::heat_link_site::HeatLinkSite;
use mw_machine::{Factory, MachineKind, Plant, Standoff};
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{
    body::Cell, BlockDef, BlockPos, Body, Chunk, ChunkPos, Registry, World, WorldEvent,
};
use std::collections::BTreeSet;

fn machine_kind() -> MachineKind {
    MachineKind {
        tier: 1,
        slots: 1,
        width: 1,
        input_cap: 1000,
        output_cap: 1000,
        tanks_in: vec![],
        tanks_out: vec![],
    }
}

#[test]
fn chunk_loaded_tracks_single_and_cross_chunk_body_cells() {
    let mut reg = Registry::new();
    let stone = reg.register(BlockDef::solid("base:stone", 1)).unwrap();
    let furnace = reg.register(BlockDef::solid("base:furnace", 1)).unwrap();
    let heater = reg
        .register(BlockDef::solid("base:foundry_controller_t3", 1))
        .unwrap();
    let converter = reg
        .register(BlockDef::solid("base:steel_converter", 1))
        .unwrap();
    let mut def = BlockDef::solid("base:test_unit", 1);
    def.body = Some(Body::Home(
        vec![Cell {
            at: [1, 0, 0],
            link: [1, 0, 0],
        }]
        .into(),
    ));
    let unit = reg.register(def).unwrap();
    let other = reg
        .register(BlockDef::solid("base:other_machine", 1))
        .unwrap();

    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    factory.machines.register(unit, machine_kind());
    factory.machines.register(other, machine_kind());
    factory.machines.register(heater, machine_kind());
    factory.machines.set_standoff(
        unit,
        Standoff {
            crowd: BTreeSet::from([1]),
            steady: BTreeSet::from([2]),
            drift: BTreeSet::new(),
        },
    );
    factory.machines.set_heat_links(heater, BTreeSet::from([3]));
    factory.register_bodies(&reg);

    let mut standoff = StandoffSite::new(&reg);
    let mut heat_links = HeatLinkSite::new(&reg);
    let mut world = World::new();

    // 跨区块多格机器：主格在 (0, 0, 0)，占位格落在 (1, 0, 0)。
    let home = BlockPos::new(15, 0, 0);
    let filler = BlockPos::new(16, 0, 0);
    let heat_pos = BlockPos::new(16, 0, 1);
    let conv_pos = BlockPos::new(17, 0, 1);
    let near_other = BlockPos::new(18, 0, 0);
    let near_furnace = BlockPos::new(18, 0, 2);

    let mut c0 = Chunk::filled(stone);
    c0.set(home.local(), unit);
    world.insert_chunk(ChunkPos::new(0, 0, 0), c0);
    let mut c1 = Chunk::filled(stone);
    c1.set(heat_pos.local(), heater);
    c1.set(conv_pos.local(), converter);
    c1.set(near_other.local(), other);
    c1.set(near_furnace.local(), furnace);
    world.insert_chunk(ChunkPos::new(1, 0, 0), c1);
    let c2 = Chunk::filled(stone);
    world.insert_chunk(ChunkPos::new(2, 0, 0), c2);

    let sync_events = vec![
        WorldEvent::BlockChanged {
            pos: home,
            old: stone,
            new: unit,
        },
        WorldEvent::BlockChanged {
            pos: heat_pos,
            old: stone,
            new: heater,
        },
        WorldEvent::BlockChanged {
            pos: near_other,
            old: stone,
            new: other,
        },
    ];
    factory
        .machines
        .sync(&mut factory.plant, |_| 0, &sync_events);

    // 不喂 BlockChanged，确保完全经由 ChunkLoaded 路径发现单格机器与跨区块占位格。
    let load_only = [
        WorldEvent::ChunkLoaded(ChunkPos::new(1, 0, 0)),
        WorldEvent::ChunkLoaded(ChunkPos::new(2, 0, 0)),
    ];
    standoff.apply(&mut factory, &world, &load_only);
    heat_links.apply(&mut factory, &world, &load_only);

    let unit_id = factory.machines.machine_at(home).unwrap();
    assert_eq!(factory.machines.machine_at(filler), Some(unit_id));
    assert!(
        factory.plant.machine(unit_id).crowded(),
        "仅载入 c1 时须经 body_cells_in 发现跨区块占位格并判为过挤"
    );
    assert!(
        factory.plant.machine(unit_id).unsteady(),
        "仅载入 c1 时须经 body_cells_in 发现跨区块占位格并判为不恒温"
    );
    let heater_id = factory.machines.machine_at(heat_pos).unwrap();
    assert!(
        factory.plant.machine(heater_id).heat_linked(),
        "借热机器挨着转炉时须判为接上热源"
    );
}
