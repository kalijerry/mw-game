//! 分格罐窗口设置的核对、回显和读档回归。

use super::{build, feed, MachineWindow, Rig, CTRL};
use mw_factory_host::{compartment_setting, CompartmentTankSettings, FactoryState, FactoryView};
use mw_mod_factory::{apply_in, check_in, FactoryOp, FactoryStage, Intent, Kind};
use mw_runtime::action::Reject;
use mw_runtime::MemoryStore;

fn configure(state: &mut FactoryState, cell: u8, fluid: Option<&str>) -> Result<(), Reject> {
    let view = FactoryView::new(state, 0);
    let intent = Intent {
        op: FactoryOp {
            kind: Kind::Configure,
            pos: [CTRL.x, CTRL.y, CTRL.z],
            item: compartment_setting(cell, fluid),
            n: 1,
        },
        expect_rev: None,
    };
    let checked = check_in(&view, &intent)?;
    let mut stage = FactoryStage::default();
    apply_in(&view, &mut stage, &checked.plan)?;
    assert_eq!(state.apply_stage(&stage).unwrap(), [1]);
    Ok(())
}

fn read_settings(state: &FactoryState) -> CompartmentTankSettings {
    let win = state.machine_window(CTRL, 0).unwrap();
    let wire = MachineWindow::decode(&win.encode()).unwrap();
    CompartmentTankSettings::decode(&wire.page)
        .unwrap()
        .unwrap()
}

#[test]
fn setting_and_clearing_a_cell_never_retypes_its_balance() {
    let mut rig = Rig::new();
    build(&mut rig);
    let water = rig.state.industry.shop.fluid_id("water").unwrap();
    let steam = rig.state.industry.shop.fluid_id("steam").unwrap();
    configure(&mut rig.state, 0, Some("water")).unwrap();
    let auto = CTRL.offset([-1, 0, 0]);
    feed(&mut rig, auto, steam, 200);
    rig.state.advance(200).unwrap();
    let cells = rig.state.process.compartment_volumes(CTRL).unwrap();
    assert_eq!(cells[0], (Some(water), 0, 0));
    assert_eq!(cells[1], (Some(steam), 200, 0));

    let inlet = CTRL.offset([1, 0, -1]);
    feed(&mut rig, inlet, water, 500);
    rig.state.advance(200).unwrap();
    rig.state
        .process
        .reserve_compartment(CTRL, Some(0), water, 750)
        .unwrap();
    assert_eq!(
        configure(&mut rig.state, 0, Some("steam")),
        Err(Reject::Invalid(mw_mod_factory::compartment_spec::OCCUPIED)),
    );
    assert_eq!(
        read_settings(&rig.state).cells[0],
        ("water".to_owned(), 750)
    );
    configure(&mut rig.state, 0, None).unwrap();
    assert_eq!(read_settings(&rig.state).cells[0], (String::new(), 750));
    assert_eq!(
        rig.state.process.compartment_volumes(CTRL).unwrap()[0],
        (Some(water), 500, 750)
    );
}

#[test]
fn empty_designation_survives_save_and_can_be_cleared() {
    let mut rig = Rig::new();
    build(&mut rig);
    configure(&mut rig.state, 3, Some("steam")).unwrap();
    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());

    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let mut restored = FactoryState::open_restored(&rig.reg, items, &recipes, 7, &mut store)
        .unwrap()
        .0;
    restored.align(0, &mut store).unwrap();
    let events: Vec<_> = rig
        .world
        .loaded()
        .map(mw_world::WorldEvent::ChunkLoaded)
        .collect();
    restored.on_events(&rig.world, &events, &mut rig.containers);
    assert_eq!(read_settings(&restored).cells[3], ("steam".to_owned(), 0));
    configure(&mut restored, 3, None).unwrap();
    assert_eq!(read_settings(&restored).cells[3], (String::new(), 0));
    assert_eq!(
        restored.process.compartment_volumes(CTRL).unwrap()[3],
        (None, 0, 0)
    );
}
