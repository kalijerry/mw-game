//! 从 `solar` 拆出：`cold_rebuild_preserves_live_machine_and_mixed_terminal_order`、`only_registered_panels_accept_a_saved_shade_and_future_edits_override_it`、`a_constant_source_gives_its_maximum_day_and_night_under_a_roof`。

use super::*;

#[test]
fn cold_rebuild_preserves_live_machine_and_mixed_terminal_order() {
    use mw_world::BlockAccess;
    let (mut f, _, mut world, wire, _) = site(false, 1);
    let at = |x| BlockPos::new(x, 1, 1);
    let panel = world.block(at(0)).unwrap();
    let bank = world.block(at(2)).unwrap();
    let press = BlockId(200);
    f.machines.register(
        press,
        MachineKind {
            tier: 1,
            slots: 1,
            width: 1,
            input_cap: 10,
            output_cap: 10,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    for (x, id) in [
        (9, press),
        (11, panel),
        (14, press),
        (3, bank),
        (6, press),
        (10, wire),
        (5, wire),
    ] {
        world.set_block(at(x), id);
    }
    apply(&mut f, &mut world);

    // Detach and reattach an early machine and source. Both move to the
    // end of their group. Extra host terminals must never become cells.
    for (x, id) in [(9, AIR), (0, AIR), (9, press), (0, panel)] {
        world.set_block(at(x), id);
    }
    let events = world.drain_events();
    assert_eq!(f.on_events(&world, &events).len(), 1);
    f.set_extra_terminals(&[at(15)]);
    world.remove_chunk(at(0).chunk()).unwrap();
    apply(&mut f, &mut world);
    assert_eq!(
        f.resident_cells().map(|(pos, _)| pos).collect::<Vec<_>>(),
        [14, 6, 9, 2, 11, 3, 0, 1, 5, 10].map(at)
    );
}

#[test]
fn only_registered_panels_accept_a_saved_shade_and_future_edits_override_it() {
    let (mut f, store, mut world, _, _) = site(true, 1);
    let panel = BlockPos::new(0, 1, 1);
    let roof = BlockPos::new(0, 5, 1);
    let battery = BlockPos::new(2, 1, 1);
    assert_eq!(f.panel_shade(panel), Some(1 << 3));
    f.restore_panel_shade(battery, u64::MAX);
    assert_eq!(f.panel_shade(battery), None);

    f.restore_panel_shade(panel, (1 << 63) | (1 << 3));
    world.set_block(roof, AIR);
    apply(&mut f, &mut world);
    assert_eq!(f.panel_shade(panel), Some(1 << 63));
    f.tick_to(120_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 0);
    f.restore_panel_shade(panel, 0);
    f.tick_to(121_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 6_000);

    world.set_block(panel, AIR);
    apply(&mut f, &mut world);
    f.restore_panel_shade(panel, u64::MAX);
    assert_eq!(f.panel_shade(panel), None);
}

#[test]
fn a_constant_source_gives_its_maximum_day_and_night_under_a_roof() {
    // 恒定源：每秒 6 单位，不看昼夜也不看屋顶；十秒 60 单位 = 60,000 毫单位，与切片无关。
    let (mut f, store, mut world, ..) = site(true, 1);
    let panel = mw_world::BlockAccess::block(&world, BlockPos::new(0, 1, 1)).unwrap();
    f.power.register_generator(
        panel,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 6,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Constant),
        },
    );
    // 重新放置以登记新规格。
    world.set_block(BlockPos::new(0, 1, 1), AIR);
    apply(&mut f, &mut world);
    world.set_block(BlockPos::new(0, 1, 1), panel);
    apply(&mut f, &mut world);
    f.tick_to(3_000).unwrap();
    f.tick_to(10_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 60_000);
}
