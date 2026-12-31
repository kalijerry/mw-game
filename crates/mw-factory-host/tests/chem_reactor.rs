//! 反应炉经生产宿主成形、按线圈准入，并从实际端口收发货物。

mod process_site_kit;

use mw_mod_machine::ProcessStall;
use mw_world::{BlockPos, Coord};
use process_site_kit::{Rig, CTRL};

fn at([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(CTRL.x + x, CTRL.y + y, CTRL.z + z)
}

fn reactor(layers: Coord) -> Rig {
    let mut rig = Rig::new();
    for (offset, name) in [
        ([0, 0, 0], "base:chem_controller_t3"),
        ([0, 1, 0], "base:reaction_coil_t2"),
        ([0, -1, 0], "base:catalyst_bed"),
        ([-1, 0, 1], "base:port_supply"),
        ([0, 0, 1], "base:port_energy_t3"),
        ([0, 0, -1], "base:port_item_in"),
        ([1, 0, -1], "base:port_fluid_in_t3"),
        ([2, 0, -1], "base:port_fluid_in_t3"),
        ([1, 0, 1], "base:port_fluid_out_t3"),
        ([2, 0, 1], "base:port_fluid_out_t3"),
        ([0, 0, 2], "base:cable_t3"),
        ([0, 0, 3], "base:solar_panel_t3"),
        ([1, 0, 2], "base:solar_panel_t3"),
        ([-1, 0, 2], "base:solar_panel_t3"),
    ] {
        rig.set(at(offset), name);
    }
    for x in 1..=layers {
        rig.set(at([x, 0, 0]), "base:shell_t3");
        rig.set(at([x, -1, 0]), "base:shell_t3");
    }
    rig.set(at([layers + 1, 0, 0]), "base:port_item_out");
    rig.flush();
    assert!(rig.state.process.view_at(CTRL).unwrap().formed);
    rig.state.advance(200_000).unwrap();
    rig
}

fn choose(rig: &mut Rig, heavy: bool) {
    let [light, severe] = mw_content::chem_reactor_temperatures();
    let id = if heavy { severe.0 } else { light.0 };
    rig.state
        .industry
        .shop
        .set_recipe_choice(CTRL, Some(id))
        .unwrap();
}

fn feed(rig: &mut Rig, oil_ml: u32, hydrogen_ml: u32) {
    for (offset, key, ml) in [
        ([1, 0, -1], "heavy_oil", oil_ml),
        ([2, 0, -1], "hydrogen", hydrogen_ml),
    ] {
        let fluid = rig.state.industry.shop.fluid_id(key).unwrap();
        let given = rig.state.industry.with_machine(at(offset), |m| {
            m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap()
        });
        assert_eq!(given, Some(ml));
    }
}

fn catalyst(rig: &mut Rig) {
    let item = rig.item_id("catalyst");
    assert_eq!(
        rig.state
            .industry
            .with_machine(CTRL.offset([-1, 0, 1]), |m| m.input.insert(item, 1)),
        Some(1)
    );
}

fn output(rig: &Rig, offset: [Coord; 3], key: &str) -> Option<u32> {
    let fluid = rig.state.industry.shop.fluid_id(key).unwrap();
    rig.state
        .industry
        .read_machine(at(offset), |m| {
            let tank = m.tanks_out[0].read().unwrap();
            tank.contents()
                .filter(|(id, _)| *id == fluid)
                .map(|(_, ml)| ml)
        })
        .flatten()
}

fn reload_process(rig: &mut Rig) {
    let bytes = rig.state.process.save();
    rig.state.process.load(&bytes).unwrap();
    rig.state
        .process
        .relink(&mut rig.state.industry.shop.factory);
    assert_eq!(rig.state.process.save(), bytes);
}

#[test]
fn coil_admits_heavy_cracking_and_both_modes_conserve_fluid() {
    let mut rig = reactor(3);
    choose(&mut rig, true);
    feed(&mut rig, 100, 40);
    catalyst(&mut rig);
    rig.state.advance(30_000).unwrap();
    let view = rig.state.process.view_at(CTRL).unwrap();
    assert_eq!(view.stall, ProcessStall::CoilTooCold);
    assert_eq!(view.supply_buf, 1);

    rig.set(CTRL.offset([0, 1, 0]), "base:reaction_coil_t4");
    rig.flush();
    rig.state.advance(24_000).unwrap();
    assert_eq!(
        rig.state.process.view_at(CTRL).unwrap().stall,
        ProcessStall::Heating
    );
    assert_eq!(
        rig.state.industry.read_machine(CTRL, |m| m.next_seq()),
        Some(0)
    );
    reload_process(&mut rig);
    rig.state.advance(8_000).unwrap();
    assert_eq!(output(&rig, [1, 0, 1], "light_oil"), Some(80));
    assert_eq!(output(&rig, [2, 0, 1], "light_gas"), Some(60));

    choose(&mut rig, false);
    feed(&mut rig, 100, 20);
    rig.state.advance(7_000).unwrap();
    assert_eq!(output(&rig, [1, 0, 1], "light_oil"), Some(80 + 120));
    assert_eq!(output(&rig, [2, 0, 1], "light_gas"), Some(60));
}

#[test]
fn three_stations_stop_before_batch_fifty_one_and_resume_with_catalyst() {
    let mut rig = reactor(7);
    assert_eq!(rig.state.process.view_at(CTRL).unwrap().slots, 3);
    choose(&mut rig, false);
    feed(&mut rig, 5_100, 1_020);
    catalyst(&mut rig);
    rig.state.advance(130_000).unwrap();
    let view = rig.state.process.view_at(CTRL).unwrap();
    assert_eq!(view.supply_buf, 0);
    assert_eq!(view.stall, ProcessStall::MissingCatalyst);
    assert_eq!(
        rig.state.industry.read_machine(CTRL, |m| m.next_seq()),
        Some(50)
    );
    assert_eq!(output(&rig, [1, 0, 1], "light_oil"), Some(6_000));

    reload_process(&mut rig);
    rig.state.advance(1_000).unwrap();
    assert_eq!(
        rig.state.process.view_at(CTRL).unwrap().stall,
        ProcessStall::MissingCatalyst
    );
    assert_eq!(
        rig.state.industry.read_machine(CTRL, |m| m.next_seq()),
        Some(50)
    );

    catalyst(&mut rig);
    rig.state.advance(7_000).unwrap();
    assert_eq!(
        rig.state.industry.read_machine(CTRL, |m| m.next_seq()),
        Some(51)
    );
}
