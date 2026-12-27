//! 从 `migration` 拆出：`loading_then_breaking_a_saved_machine_returns_parked_stock_once`、`reloading_changed_terrain_reconciles_only_the_returning_devices`。

use super::*;

#[test]
fn loading_then_breaking_a_saved_machine_returns_parked_stock_once() {
    let mut site = Legacy::new();
    let pos = BlockPos::new(0, 3, -9);
    let machine = site
        .reg
        .register(mw_world::BlockDef::solid("base:fixture", 1))
        .unwrap();
    site.factory.machines.register(
        machine,
        mw_machine::MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 10,
            output_cap: 10,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    site.factory.machines.park(
        pos,
        mw_machine::MachineState {
            input: vec![mw_machine::SlotState {
                item: 7,
                count: 4,
                reserved: 0,
                cap: 10,
            }],
            output: vec![],
            order: None,
            choice: None,
            faces: 0,
            batches: vec![],
            next_seq: 0,
            energy_used: 0,
            warm_ms: 0,
            warm_odd: false,
            residue: None,
            crowded: false,
            unsteady: false,
            valve_open: false,
            tanks_in: vec![],
            tanks_out: vec![],
            reserved_out: vec![],
            turn: Default::default(),
        },
    );
    let mut chunk = Chunk::default();
    chunk.set(pos.local(), machine);
    site.world.insert_chunk(pos.chunk(), chunk);
    site.world.set_block(pos, AIR);
    let events = site.world.drain_events();
    let drops = site::apply(&mut site.factory, &site.world, &events);
    assert_eq!(drops.len(), 1);
    assert_eq!(drops[0].pos, pos);
    assert_eq!(drops[0].items, vec![(7, 4)]);
    assert!(site.factory.machines.parked().next().is_none());
    assert!(site.factory.machines.machine_at(pos).is_none());
}

#[test]
fn reloading_changed_terrain_reconciles_only_the_returning_devices() {
    let mut site = Legacy::new();
    let pos = BlockPos::new(15, 0, -1);
    let c = pos.chunk();
    site.world.insert_chunk(c, Chunk::default());
    let bank = site.reg.lookup("base:battery").unwrap();
    let generator = site.reg.lookup("base:generator").unwrap();
    // 同一批先放置再卸载，在重新载入的区块里电池已换成发电机。
    site.world.set_block(pos, bank);
    let mut chunk = site.world.remove_chunk(c).unwrap();
    chunk.set(pos.local(), generator);
    site.world.insert_chunk(c, chunk);
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert!(site.factory.power.store_at(pos).is_none());
    assert!(site.factory.power.source_at(pos).is_some());
    assert_eq!(
        site.factory.terminals_in(c).collect::<Vec<_>>(),
        [(pos, generator)]
    );

    // 再进入一片纯空气，不会留下虚假的电源。
    site.world.remove_chunk(c).unwrap();
    site.world.insert_chunk(c, Chunk::default());
    let events = site.world.drain_events();
    site::apply(&mut site.factory, &site.world, &events);
    assert!(site.factory.power.source_at(pos).is_none());
    assert_eq!(site.factory.terminals_in(c).count(), 0);
}
