//! 分格储罐的成形、隔液、按格拒收、拆隔板暂停和存档回归。

mod compartment_tank_legacy_t1;
mod compartment_tank_window;
mod process_site_kit;

use mw_factory_host::{
    FactoryState, MachineWindow, COMPARTMENT_AUTO_FULL, COMPARTMENT_CELL_FULL,
    COMPARTMENT_CELL_MIXED, COMPARTMENT_TANK_BROKEN, COMPARTMENT_TANK_READY,
};
use mw_machine::industry_misc::tank::TankError;
use mw_runtime::MemoryStore;
use mw_world::BlockPos;
use process_site_kit::{Rig, CTRL};

fn build(rig: &mut Rig) {
    rig.set(CTRL, "base:compartment_tank_controller_t1");
    for x in [1, 3, 5, 7] {
        rig.set(CTRL.offset([x, 0, 0]), "base:tank_cell_t1");
        rig.set(CTRL.offset([x + 1, 0, 0]), "base:shell_t1");
        rig.set(CTRL.offset([x, -1, 0]), "base:shell_t1");
        rig.set(CTRL.offset([x, 1, 0]), "base:shell_t1");
    }
    rig.set(CTRL.offset([9, 0, 0]), "base:shell_t1");
    rig.set(CTRL.offset([1, 0, -1]), "base:port_fluid_in_t1");
    rig.set(CTRL.offset([-1, 0, 0]), "base:port_fluid_multi_t1");
    rig.flush();
    assert!(rig.state.process.view_at(CTRL).unwrap().formed);
    assert!(!rig.state.tanks.is_tank(&rig.world, CTRL));
    assert_eq!(
        rig.state
            .industry
            .read_machine(CTRL, |m| m.tanks_in.len() + m.tanks_out.len()),
        Some(0)
    );
}

fn feed(rig: &mut Rig, pos: BlockPos, fluid: u32, ml: u32) {
    rig.state
        .industry
        .with_machine(pos, |machine| {
            assert_eq!(machine.tanks_in[0].write().unwrap().fill(fluid, ml), Ok(ml));
        })
        .unwrap();
}

fn buffer(rig: &Rig, pos: BlockPos) -> u32 {
    rig.state
        .industry
        .read_machine(pos, |m| m.tanks_in[0].read().unwrap().amount())
        .unwrap()
}

#[test]
fn numbered_and_automatic_ports_use_distinct_cells() {
    let mut rig = Rig::new();
    build(&mut rig);
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let steam = rig.state.industry.shop.fluid_id("steam").unwrap();
    let numbered = CTRL.offset([1, 0, -1]);
    let automatic = CTRL.offset([-1, 0, 0]);

    assert_eq!(
        rig.state
            .process
            .reserve_compartment(CTRL, Some(0), water, 99_500),
        Ok(0)
    );
    assert_eq!(
        rig.state
            .process
            .reserve_compartment(CTRL, Some(0), steam, 1),
        Err(TankError::WrongFluid(0))
    );
    assert_eq!(
        rig.state
            .process
            .reserve_compartment(CTRL, Some(0), water, 501),
        Err(TankError::CellFull(0))
    );
    feed(&mut rig, numbered, water, 600);
    feed(&mut rig, automatic, steam, 700);
    rig.state.advance(200).unwrap();
    assert_eq!(buffer(&rig, numbered), 600);
    assert_eq!(buffer(&rig, automatic), 0);
    assert_window(&rig, COMPARTMENT_CELL_FULL, "1");
    let cells = rig.state.process.compartment_volumes(CTRL).unwrap();
    assert_eq!(cells[0], (Some(water), 0, 99_500));
    assert_eq!(cells[1], (Some(steam), 700, 0));

    rig.state
        .process
        .release_compartment(CTRL, 0, water, 1_000)
        .unwrap();
    rig.state.advance(200).unwrap();
    assert_eq!(buffer(&rig, numbered), 0);
    assert_window(&rig, COMPARTMENT_TANK_READY, "");
    assert_eq!(
        rig.state.process.compartment_volumes(CTRL).unwrap()[0],
        (Some(water), 600, 98_500)
    );

    let outlet = CTRL.offset([1, 0, 1]);
    rig.set(outlet, "base:port_fluid_out_t1");
    rig.flush();
    rig.state.advance(200).unwrap();
    assert_eq!(
        rig.state
            .industry
            .read_machine(outlet, |m| m.tanks_out[0].read().unwrap().contents()),
        Some(Some((water, 600)))
    );
    let cells = rig.state.process.compartment_volumes(CTRL).unwrap();
    assert_eq!(cells[0], (Some(water), 0, 98_500));
    assert_eq!(cells[1], (Some(steam), 700, 0));
}

fn assert_window(rig: &Rig, reason: u8, detail: &str) {
    let window = rig.state.machine_window(CTRL, 1).unwrap();
    let decoded = MachineWindow::decode(&window.encode()).unwrap();
    assert_eq!(decoded.state, mw_factory_host::WindowState::Idle);
    assert_eq!(decoded.reason, reason);
    assert_eq!(decoded.reason_item, detail);
}

#[test]
fn window_reports_mixed_numbered_cell_then_blocked_automatic_inlet() {
    let mut rig = Rig::new();
    build(&mut rig);
    assert_window(&rig, COMPARTMENT_TANK_READY, "");
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let steam = rig.state.industry.shop.fluid_id("steam").unwrap();
    for cell in 0..4 {
        rig.state
            .process
            .reserve_compartment(CTRL, Some(cell), water, 100_000)
            .unwrap();
    }

    let numbered = CTRL.offset([1, 0, -1]);
    let automatic = CTRL.offset([-1, 0, 0]);
    feed(&mut rig, numbered, steam, 500);
    feed(&mut rig, automatic, steam, 500);
    rig.state.advance(200).unwrap();
    assert_window(&rig, COMPARTMENT_CELL_MIXED, "1");

    rig.set(numbered, "base:air");
    rig.flush();
    assert_eq!(buffer(&rig, automatic), 500);
    assert_window(&rig, COMPARTMENT_AUTO_FULL, "");

    rig.state
        .process
        .release_compartment(CTRL, 2, water, 100_000)
        .unwrap();
    rig.state.advance(200).unwrap();
    assert_eq!(buffer(&rig, automatic), 0);
    assert_window(&rig, COMPARTMENT_TANK_READY, "");
}

#[test]
fn broken_partition_preserves_volume_and_reservations_after_reload() {
    let mut rig = Rig::new();
    build(&mut rig);
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let numbered = CTRL.offset([1, 0, -1]);
    feed(&mut rig, numbered, water, 250);
    rig.state.advance(200).unwrap();
    rig.state
        .process
        .reserve_compartment(CTRL, Some(0), water, 100)
        .unwrap();

    let partition = CTRL.offset([2, 0, 0]);
    rig.set(partition, "base:air");
    rig.flush();
    feed(&mut rig, numbered, water, 500);
    rig.state.advance(200).unwrap();
    let view = rig.state.process.view_at(CTRL).unwrap();
    assert!(!view.formed);
    assert!(view.issues.iter().any(|i| i.pos == partition));
    assert_eq!(buffer(&rig, numbered), 500);
    assert_eq!(
        rig.state.process.deliver_compartment(CTRL, 0, water, 100),
        Err(TankError::Unavailable)
    );
    let window = rig.state.machine_window(CTRL, 1).unwrap();
    assert_eq!(window.tanks[0].amount, 250);
    assert_window(&rig, COMPARTMENT_TANK_BROKEN, "");

    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let (mut restored, _) =
        FactoryState::open_restored(&rig.reg, items, &recipes, 7, &mut store).unwrap();
    restored
        .align(rig.state.industry.now_ms(), &mut store)
        .unwrap();
    let load_events: Vec<_> = rig
        .world
        .loaded()
        .map(mw_world::WorldEvent::ChunkLoaded)
        .collect();
    restored.on_events(&rig.world, &load_events, &mut rig.containers);
    rig.state = restored;
    assert_eq!(
        rig.state.process.compartment_volumes(CTRL).unwrap()[0],
        (Some(water), 250, 100)
    );
    assert_eq!(buffer(&rig, numbered), 500);

    rig.set(partition, "base:shell_t1");
    rig.flush();
    rig.state.advance(200).unwrap();
    assert_eq!(buffer(&rig, numbered), 0);
    assert_eq!(
        rig.state.process.compartment_volumes(CTRL).unwrap()[0],
        (Some(water), 750, 100)
    );

    rig.set(CTRL, "base:air");
    let events = rig.world.drain_events();
    let drops = rig
        .state
        .on_events(&rig.world, &events, &mut rig.containers);
    assert_eq!(
        drops
            .iter()
            .flat_map(|d| d.fluids.iter().copied())
            .collect::<Vec<_>>(),
        vec![(water, 750)]
    );
}
