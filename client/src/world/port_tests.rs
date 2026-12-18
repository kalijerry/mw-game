use super::{Block::*, Cell, Change::*, Channel::*, Face::*, Mode::*, Vec3, World};
use serde_json::{json, Value};

const GENERATOR: Cell = [-4, 0, 0];
const PRESS: Cell = [-2, 0, 0];
const ASSEMBLER: Cell = [1, 0, 0];
const WAREHOUSE: Cell = [4, 0, 0];

#[test]
fn machine_describes_faces_and_only_cycles_supported_modes() {
    let mut w = World::new(true);
    let m = w.machine(ASSEMBLER).unwrap();
    assert_eq!(m.items, [Both; 6]);
    assert_eq!(m.power, [Input; 6]);
    assert_eq!(
        m.neighbors,
        [None, Some(Cable), Some(Pipe), Some(Pipe), None, Some(Plate)]
    );
    for (action, mode) in [
        (Next, Off),
        (Next, Input),
        (Next, Output),
        (Next, Both),
        (Previous, Output),
        (Disable, Off),
    ] {
        w.change_face(ASSEMBLER, Item, Front, action).unwrap();
        assert_eq!(w.machine(ASSEMBLER).unwrap().items[Front.index()], mode);
        assert_eq!(w.links(), 31);
    }
    let revision = w.revision;
    w.change_face(ASSEMBLER, Item, Front, Disable).unwrap();
    assert!(w.change_face(GENERATOR, Item, Front, Next).is_err());
    assert!(w.change_face(WAREHOUSE, Power, Back, Previous).is_err());
    assert!(w.change_face([0, 0, 0], Item, Left, Disable).is_err());
    assert!(w.change_face([0, 1, 0], Item, Left, Disable).is_err());
    assert_eq!(w.revision, revision);
}

#[test]
fn power_must_leave_a_generator_and_enter_an_enabled_consumer() {
    let mut w = World::new(true);
    let press_before = w.view()["press_progress_ms"].clone();
    assert!(w.conduit_joins([-3, 0, 0], Cable)[0]);
    w.change_face(PRESS, Power, Left, Disable).unwrap();
    assert_eq!(w.links(), 31); // a second cable supplies the back
    assert!(!w.conduit_joins([-3, 0, 0], Cable)[0]);
    w.change_face(PRESS, Power, Back, Disable).unwrap();
    assert_eq!(w.live.len(), 6);
    assert_eq!(w.links(), 30);
    w.advance(1000);
    assert_eq!(w.view()["press_progress_ms"], press_before);
    w.change_face(PRESS, Power, Left, Previous).unwrap();
    assert_eq!(w.links(), 31);
    w.change_face(GENERATOR, Power, Right, Disable).unwrap();
    assert!(w.live.is_empty());
    assert_eq!(w.links(), 28);
    assert!(!w.conduit_joins([-3, 0, 0], Cable)[1]);
    w.change_face(GENERATOR, Power, Right, Next).unwrap();
    assert_eq!(w.links(), 31);
    w.change_face(ASSEMBLER, Power, Back, Disable).unwrap();
    assert_eq!(w.links(), 29);
}

#[test]
fn incompatible_directions_interrupt_only_the_affected_route() {
    let mut w = World::new(true);
    w.change_face(ASSEMBLER, Item, Left, Previous).unwrap(); // output cannot receive
    assert_eq!(w.links(), 27);
    let transit = w.view()["transit_progress_ms"].clone();
    assert_eq!(transit, json!([5000]));
    w.advance(12_000);
    assert_eq!(w.view()["transit_progress_ms"], transit);
    w.change_face(ASSEMBLER, Item, Left, Previous).unwrap();
    assert_eq!(w.links(), 31);
    w.change_face(ASSEMBLER, Item, Right, Next).unwrap();
    w.change_face(ASSEMBLER, Item, Right, Next).unwrap(); // input cannot send
    assert_eq!(w.links(), 23);
    w.change_face(ASSEMBLER, Item, Right, Next).unwrap();
    assert_eq!(w.links(), 31);
    w.change_face(WAREHOUSE, Item, Left, Disable).unwrap();
    assert_eq!(w.links(), 23);
    let mut resume = World::restore(&w.save()).unwrap();
    resume.change_face(WAREHOUSE, Item, Left, Next).unwrap();
    assert_eq!(resume.links(), 31);
    resume.advance(2_000_000);
    assert_eq!(resume.view()["stock"], 10_000);
    assert_eq!(resume.view()["delivered"], 10_000);
}

#[test]
fn closing_direct_ports_finds_a_longer_path_from_above() {
    let mut w = World::new(true);
    for x in -2..=1 {
        w.blocks.insert([x, 1, 0], Pipe);
    }
    w.reconnect();
    assert_eq!(w.transfer.len(), 4);
    w.change_face(ASSEMBLER, Item, Left, Disable).unwrap();
    assert_eq!(w.transfer[w.transfer.len() - 2], [1, 1, 0]);
    assert!(!w.conduit_joins([0, 0, 0], Pipe)[0]);
    w.change_face(PRESS, Item, Right, Disable).unwrap();
    assert_eq!(
        w.transfer,
        [
            PRESS,
            [-2, 1, 0],
            [-1, 1, 0],
            [0, 1, 0],
            [1, 1, 0],
            ASSEMBLER
        ]
    );
    assert_eq!(w.links(), 31);
    w.change_face(ASSEMBLER, Item, Top, Disable).unwrap();
    assert_eq!(w.links(), 27);
    assert!(!w.conduit_joins([1, 1, 0], Pipe)[3]);
}

#[test]
fn moving_undoing_and_saving_removed_machines_preserve_configuration() {
    let mut w = World::new(true);
    w.change_face(ASSEMBLER, Item, Left, Disable).unwrap();
    w.eye = Vec3::new(1.5, 3.1, 0.5);
    w.pitch = -std::f32::consts::FRAC_PI_2;
    w.edit(true, Assembler).unwrap();
    assert!(w.machine(ASSEMBLER).is_none());
    let mut restored = World::restore(&w.save()).unwrap();
    restored.edit(false, Assembler).unwrap();
    assert_eq!(
        restored.machine(ASSEMBLER).unwrap().items[Left.index()],
        Off
    );
    assert_eq!(restored.links(), 27);

    let moved = [1, 0, 2];
    w.eye.z = 2.5;
    w.edit(false, Assembler).unwrap();
    assert_eq!(w.machine(moved).unwrap().items[Left.index()], Off);
    w.change_face(moved, Item, Left, Next).unwrap();
    w.undo().unwrap();
    w.undo().unwrap();
    assert!(w.machine(moved).is_none());
    assert_eq!(w.machine(ASSEMBLER).unwrap().items[Left.index()], Input);
    assert_eq!(w.links(), 31);
}

#[test]
fn legacy_world_rejects_a_manual_factory_instead_of_losing_its_settings() {
    for cell in [PRESS, ASSEMBLER] {
        let mut world = World::new(true);
        world.toggle_output(cell).unwrap();
        let save = world.save();
        let reloaded = World::restore(&save).unwrap();
        assert_eq!(reloaded.panel_view(), world.panel_view());
        let mut legacy: Value = serde_json::from_str(&save).unwrap();
        legacy["version"] = json!(1);
        legacy.as_object_mut().unwrap().remove("ports");
        assert!(World::restore(&legacy.to_string()).is_err());
    }
}

#[test]
fn restore_validates_ports_and_v1_defaults() {
    let w = World::new(true);
    let data: Value = serde_json::from_str(&w.save()).unwrap();
    let mut legacy = data.clone();
    legacy.as_object_mut().unwrap().remove("ports");
    assert!(World::restore(&legacy.to_string()).is_err());
    legacy["version"] = json!(1);
    let restored = World::restore(&legacy.to_string()).unwrap();
    assert_eq!(restored.view(), w.view());
    assert_eq!(restored.machine(ASSEMBLER), w.machine(ASSEMBLER));
    for (path, value) in [
        ("/version", json!(1)),
        ("/ports/0/block", json!("press")),
        ("/ports/0/items/0", json!("output")),
        ("/ports/1/power/0", json!("both")),
        ("/ports/2/items", json!([])),
        ("/ports/3/items/2", json!("off")), // conflicts with saved connection bits
    ] {
        let mut invalid = data.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        assert!(World::restore(&invalid.to_string()).is_err(), "{path}");
    }
}
