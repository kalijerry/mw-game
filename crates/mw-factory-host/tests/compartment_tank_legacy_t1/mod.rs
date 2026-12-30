//! 旧单罐存量、现有分格预留和跨域接管的回归。

use super::{build, FactoryState, MemoryStore, Rig, CTRL};
use mw_runtime::{StateStore, Writer};
use mw_world::{BlockRegistry, WorldEvent, AIR};

fn write_legacy_tank(store: &mut MemoryStore, fluid: u32, amount: u32) {
    // 旧 tanks 域的整域版本 1：版本、计数、位置、容量、流体编号、实存。
    let mut out = Writer::new();
    out.u8(1)
        .u32(1)
        .pos(CTRL)
        .u32(400_000)
        .u32(fluid)
        .u32(amount);
    store.write_state("tanks", &out.finish()).unwrap();
}

fn reopen(rig: &Rig, store: &mut MemoryStore) -> FactoryState {
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    FactoryState::open_restored(&rig.reg, items, &recipes, 7, store)
        .unwrap()
        .0
}

fn loaded_events(rig: &Rig) -> Vec<WorldEvent> {
    rig.world.loaded().map(WorldEvent::ChunkLoaded).collect()
}

#[test]
fn old_tank_migrates_across_cells_after_process_state_is_restored() {
    let mut rig = Rig::new();
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());
    write_legacy_tank(&mut store, water, 350_123);

    let mut state = reopen(&rig, &mut store);
    rig.set(CTRL, "base:compartment_tank_controller_t1");
    let events = rig.world.drain_events();
    state.on_events(&rig.world, &events, &mut rig.containers);
    assert!(state.tanks.holds(CTRL));
    assert_eq!(
        state.process.compartment_volumes(CTRL).unwrap()[0],
        (None, 0, 0)
    );

    state.align(0, &mut store).unwrap();
    let expected = vec![
        (Some(water), 100_000, 0),
        (Some(water), 100_000, 0),
        (Some(water), 100_000, 0),
        (Some(water), 50_123, 0),
    ];
    assert!(!state.tanks.holds(CTRL));
    assert_eq!(
        state.process.compartment_volumes(CTRL),
        Some(expected.clone())
    );

    assert!(state.save_domains(&mut store).is_empty());
    let mut state = reopen(&rig, &mut store);
    state.align(0, &mut store).unwrap();
    state.on_events(&rig.world, &loaded_events(&rig), &mut rig.containers);
    assert!(!state.tanks.holds(CTRL));
    assert_eq!(state.process.compartment_volumes(CTRL), Some(expected));
}

#[test]
fn full_destination_preserves_legacy_amount_and_existing_reservation_until_retry() {
    let mut rig = Rig::new();
    build(&mut rig);
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let steam = rig.state.industry.shop.fluid_id("steam").unwrap();
    rig.state
        .process
        .reserve_compartment(CTRL, Some(0), water, 2_000)
        .unwrap();

    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());
    write_legacy_tank(&mut store, steam, 300_001);
    let mut state = reopen(&rig, &mut store);
    state.align(0, &mut store).unwrap();

    // Formed structures are reattached using this synthetic placement after their data is loaded.
    let new = rig
        .reg
        .lookup("base:compartment_tank_controller_t1")
        .unwrap();
    let event = WorldEvent::BlockChanged {
        pos: CTRL,
        old: AIR,
        new,
    };
    state.on_events(&rig.world, &[event], &mut rig.containers);
    assert!(state.tanks.holds(CTRL));
    assert_eq!(
        state.process.compartment_volumes(CTRL).unwrap(),
        vec![
            (Some(water), 0, 2_000),
            (None, 0, 0),
            (None, 0, 0),
            (None, 0, 0)
        ]
    );

    assert!(state.save_domains(&mut store).is_empty());
    let mut state = reopen(&rig, &mut store);
    state.align(0, &mut store).unwrap();
    state.on_events(&rig.world, &loaded_events(&rig), &mut rig.containers);
    assert!(state.tanks.holds(CTRL));
    state
        .process
        .release_compartment(CTRL, 0, water, 2_000)
        .unwrap();
    state.on_events(&rig.world, &[], &mut rig.containers);
    assert!(!state.tanks.holds(CTRL));
    assert_eq!(
        state.process.compartment_volumes(CTRL).unwrap(),
        vec![
            (Some(steam), 100_000, 0),
            (Some(steam), 100_000, 0),
            (Some(steam), 100_000, 0),
            (Some(steam), 1, 0),
        ]
    );
}
