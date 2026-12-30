//! Sided face filtering test split out of `links.rs` to stay under the line limit.
mod common;
use common::*;
use mw_logistics::belt::{Line, Segment};
use mw_logistics::client::ItemLink;
use mw_logistics::store::{Chest, ItemStore};
use mw_logistics::Stack;
use mw_machine::*;
use std::sync::{Arc, RwLock};

#[test]
fn a_closed_face_blocks_the_line_until_it_is_opened_again() {
    let mut f = Factory::new(plant(0));
    let id = f.plant.add_machine(machine(3, 1, 0, 100));
    let _link = ItemLink {
        line: Line::new(vec![Segment::FAST]),
        pump: None,
        motor: None,
        src: Arc::new(RwLock::new(Chest::new(1, 64))),
        dst: f.machine_face(id, vec![PLATE]).unwrap(),
    };
    let face = f.sided_face(id, 1_024, Some(2)).unwrap();
    let ore = Stack {
        item: ORE,
        count: 4,
    };
    let set = |f: &mut Factory, mode| {
        f.plant.machine_mut(id).set_face_mode(2, mode);
        f.plant.sync_ports();
    };
    set(&mut f, FaceMode::Out);
    assert_eq!(face.write().unwrap().give(ore), 0, "只出的面不收货");
    set(&mut f, FaceMode::In);
    assert_eq!(face.write().unwrap().give(ore), 4);
    f.plant.machine_mut(id).output.insert(PLATE, 3);
    f.plant.sync_ports();
    assert!(
        face.write().unwrap().take(8, &|_| true).is_none(),
        "只进的面取不走"
    );
    set(&mut f, FaceMode::Both);
    assert_eq!(face.write().unwrap().take(8, &|_| true).unwrap().count, 3);
}

#[test]
fn an_output_face_leaves_the_packet_in_transit_until_it_can_be_received() {
    let mut f = Factory::new(plant(0));
    let mut inputs = RecipeInputs::new();
    inputs.insert(1, Arc::from([ORE]));
    let mut m = machine(3, 1, 0, 100).with_recipe_inputs(Arc::new(inputs));
    m.set_recipe_choice(Some(1));
    let mut config = FaceConfig::new();
    assert!(config.set_auto_output_face(Some(2)));
    m.set_faces(config.faces);
    m.input.set_capacity(ORE, 2);
    let id = f.plant.add_machine(m);
    let face = f.sided_face(id, 0, Some(2)).unwrap();
    let mut src = Chest::new(1, 64);
    let mut line = Line::new(vec![Segment::FAST]);
    let ore = Stack {
        item: ORE,
        count: 4,
    };
    assert_eq!(src.give(ore), ore.count);

    line.advance(
        u64::from(Segment::FAST.service_ms),
        &mut src,
        &mut *face.write().unwrap(),
    );
    assert_eq!(line.packets().next().unwrap().stack, ore);
    assert_eq!(src.take(ore.count, &|_| true), None);
    assert_eq!(f.plant.machine(id).input.count(ORE), 0);

    f.plant.machine_mut(id).set_face_mode(2, FaceMode::In);
    f.plant.sync_ports();
    assert_eq!(face.write().unwrap().give(Stack { item: PLATE, ..ore }), 0);
    line.advance(0, &mut src, &mut *face.write().unwrap());
    assert_eq!(f.plant.machine(id).input.count(ORE), 2);
    assert_eq!(
        line.packets().next().unwrap().stack,
        Stack { count: 2, ..ore }
    );

    f.plant.machine_mut(id).input.set_capacity(ORE, 4);
    f.plant.sync_ports();
    line.advance(0, &mut src, &mut *face.write().unwrap());
    assert_eq!(line.in_transit(), 0);
    assert_eq!(f.plant.machine(id).input.count(ORE), ore.count);
}

#[test]
fn invalid_faces_refuse_io_instead_of_using_unconfigured_bits() {
    let mut f = Factory::new(plant(0));
    let mut m = machine(3, 1, 0, 100);
    m.output.insert(PLATE, 3);
    let id = f.plant.add_machine(m);
    let ore = Stack {
        item: ORE,
        count: 4,
    };

    for side in [6, usize::MAX] {
        let face = f.sided_face(id, PLATE + 1, Some(side)).unwrap();
        let mut face = face.write().unwrap();
        assert_eq!(face.give(ore), 0);
        assert_eq!(face.take_any(3), None);
    }
    let unsided = f.machine_face_range(id, PLATE + 1).unwrap();
    assert_eq!(unsided.write().unwrap().give(ore), ore.count);
    assert_eq!(unsided.write().unwrap().take_any(3).unwrap().count, 3);
}
