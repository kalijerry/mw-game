//! 分段装配线的权威工厂时钟和实体口位接入。

mod process_site_kit;

use mw_factory_host::FactoryState;
use mw_machine::{ItemIo, MachineView};
use mw_mod_logistics::site::Containers;
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, Coord, WorldEvent};
use process_site_kit::{Rig, CTRL};

const INPUTS: [(&str, u32); 5] = [
    ("iron_plate", 2),
    ("wire", 2),
    ("gear_iron", 1),
    ("insulation_layer", 1),
    ("circuit", 1),
];

fn line(third_stage_batches: u32) -> Rig {
    let mut rig = Rig::new();
    rig.set(CTRL, "base:assembly_line_controller_t3");
    rig.set(CTRL.offset([0, 0, 1]), "base:port_energy_t3");
    rig.set(CTRL.offset([0, 0, 2]), "base:cable_t3");
    rig.set(CTRL.offset([0, 0, 3]), "base:generator_rare_earth_t3");
    for index in 1..=5 {
        rig.set(CTRL.offset([index, 0, 0]), "base:shell_t3");
        rig.set(CTRL.offset([index, 1, 0]), "base:port_item_in");
    }
    rig.set(CTRL.offset([6, 0, 0]), "base:port_item_out");
    rig.flush();
    let view = rig.state.process.view_at(CTRL).unwrap();
    assert!(view.formed);
    assert_eq!(view.segments, 5);
    rig.state
        .industry
        .add_fuel(CTRL.offset([0, 0, 3]), "coal", 10);
    for (stage, (_, count)) in INPUTS.into_iter().enumerate() {
        let batches = if stage == 2 { third_stage_batches } else { 10 };
        feed(&mut rig, stage, count * batches);
    }
    rig
}

fn feed(rig: &mut Rig, stage: usize, n: u32) {
    let id = rig.item_id(INPUTS[stage].0);
    let pos = BlockPos::new(CTRL.x + (stage + 1) as Coord, CTRL.y + 1, CTRL.z);
    let actual = rig
        .state
        .industry
        .with_machine(pos, |machine| machine.insert(id, n));
    assert_eq!(actual, Some(n));
}

fn produced(rig: &Rig) -> u32 {
    let item = rig.item_id("assembly_servo_drive");
    rig.state
        .industry
        .read_machine(CTRL.offset([6, 0, 0]), |machine| machine.output.count(item))
        .unwrap()
}

#[test]
fn five_segments_complete_first_batch_at_20_seconds_and_tenth_at_56() {
    let mut stepped = line(10);
    stepped.state.advance(19_999).unwrap();
    assert_eq!(produced(&stepped), 0);
    stepped.state.advance(1).unwrap();
    assert_eq!(produced(&stepped), 3);
    stepped.state.advance(35_999).unwrap();
    assert_eq!(produced(&stepped), 27);
    stepped.state.advance(1).unwrap();
    assert_eq!(produced(&stepped), 30);

    let mut single_step = line(10);
    single_step.state.advance(56_000).unwrap();
    assert_eq!(produced(&single_step), produced(&stepped));
}

#[test]
fn missing_third_segment_feed_does_not_delay_batches_past_that_segment() {
    let mut rig = line(6);
    rig.state.advance(36_000).unwrap();
    feed(&mut rig, 2, 4);
    rig.state.advance(4_000).unwrap();
    assert_eq!(produced(&rig), 18);
    rig.state.advance(7_999).unwrap();
    assert_eq!(produced(&rig), 18);
    rig.state.advance(1).unwrap();
    assert_eq!(produced(&rig), 21);
    rig.state.advance(12_000).unwrap();
    assert_eq!(produced(&rig), 30);
}

#[test]
fn reopening_keeps_inflight_progress_and_output_reservations() {
    let mut rig = line(10);
    let drive = rig.item_id("assembly_servo_drive");
    rig.state.advance(6_500).unwrap();
    let ledger = |state: &FactoryState| {
        state
            .industry
            .read_machine(CTRL, |machine| {
                let progress: Vec<_> = machine
                    .batches()
                    .into_iter()
                    .map(|batch| batch.progress_ms)
                    .collect();
                (progress, machine.output.reserved(drive))
            })
            .unwrap()
    };
    let before = ledger(&rig.state);
    assert_eq!(before, (vec![6_500, 2_500], 6));

    let mut store = MemoryStore::default();
    assert!(rig.state.save_domains(&mut store).is_empty());
    let (items, recipes) = mw_content::plant_items_with(r#"{"items":[]}"#).unwrap();
    let (mut reopened, _) =
        FactoryState::open_restored(&rig.reg, items, &recipes, 7, &mut store).unwrap();
    reopened
        .align(rig.state.industry.now_ms(), &mut store)
        .unwrap();
    let loaded: Vec<_> = rig.world.loaded().map(WorldEvent::ChunkLoaded).collect();
    let mut containers = Containers::new(&rig.reg, 64);
    reopened.on_events(&rig.world, &loaded, &mut containers);
    assert!(reopened.process.view_at(CTRL).unwrap().formed);
    assert_eq!(ledger(&reopened), before);

    rig.state = reopened;
    rig.state.advance(13_499).unwrap();
    assert_eq!(produced(&rig), 0);
    rig.state.advance(1).unwrap();
    assert_eq!(produced(&rig), 3);
}

#[test]
fn full_output_and_controller_buffer_leave_first_segment_inputs_untouched() {
    let mut rig = line(10);
    let drive = rig.item_id("assembly_servo_drive");
    let plates = rig.item_id("iron_plate");
    for pos in [CTRL, CTRL.offset([6, 0, 0])] {
        rig.state
            .industry
            .with_machine(pos, |machine| {
                let capacity = machine.output.capacity(drive);
                assert!(capacity >= 3);
                assert_eq!(machine.output.insert(drive, capacity), capacity);
            })
            .unwrap();
    }
    let inlet_plates = |state: &FactoryState| {
        state
            .industry
            .read_machine(CTRL.offset([1, 1, 0]), |machine| {
                machine.input.count(plates)
            })
            .unwrap()
    };
    let ledger = |state: &FactoryState| {
        state
            .industry
            .read_machine(CTRL, |machine| {
                (machine.batches().len(), machine.output.reserved(drive))
            })
            .unwrap()
    };
    rig.state.advance(4_000).unwrap();
    assert_eq!(inlet_plates(&rig.state), 20);
    assert_eq!(ledger(&rig.state), (0, 0));

    let outlet = CTRL.offset([6, 0, 0]);
    let free_outlet = |rig: &mut Rig, n| {
        let moved = rig
            .state
            .industry
            .with_machine(outlet, |machine| machine.output.extract(drive, n));
        assert_eq!(moved, Some(n));
    };
    free_outlet(&mut rig, 2);
    rig.state.advance(100).unwrap();
    assert_eq!(inlet_plates(&rig.state), 20);
    assert_eq!(ledger(&rig.state), (0, 0));

    free_outlet(&mut rig, 1);
    rig.state.advance(100).unwrap();
    assert_eq!(inlet_plates(&rig.state), 18);
    assert_eq!(ledger(&rig.state), (1, 3));
}

#[test]
fn window_reports_the_line_instead_of_a_switched_off_controller() {
    use mw_factory_host::{WindowState, ASSEMBLY_LENGTH};
    const SWITCHED_OFF: u8 = 6;
    let mut rig = line(10);
    rig.state.advance(6_500).unwrap();
    let running = rig.state.machine_window(CTRL, 1).unwrap();
    assert_eq!(running.state, WindowState::Running);
    assert_ne!(running.reason, SWITCHED_OFF);

    let longer = running
        .recipes
        .iter()
        .find(|r| r.inputs.len() == 7)
        .unwrap()
        .id;
    let mut idle = line(10);
    idle.state
        .industry
        .shop
        .set_recipe_choice(CTRL, Some(longer))
        .unwrap();
    idle.state.advance(100).unwrap();
    let window = idle.state.machine_window(CTRL, 1).unwrap();
    assert_eq!(window.state, WindowState::Idle);
    assert_eq!(window.reason, ASSEMBLY_LENGTH);
    assert_eq!(window.reason_item, "7");
}
