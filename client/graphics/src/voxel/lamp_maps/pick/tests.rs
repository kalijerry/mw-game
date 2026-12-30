//! 选灯顺序、交接和亮度分配的测试。
use super::*;

#[test]
fn lamps_facing_away_wait_behind_the_others() {
    let lamp = |side| Lamp {
        panel: [0; 2],
        at: [0.; 3],
        color: [255; 3],
        level: 14,
        side,
    };
    let eye = Vec3::new(0., 3., 0.);
    assert_eq!(rank(&lamp([0; 3]), eye), 3.);
    assert_eq!(rank(&lamp([0, 1, 0]), eye), 3.);
    assert_eq!(rank(&lamp([0, -1, 0]), eye), 3. + BEHIND);
}

#[test]
fn a_fading_map_and_the_list_add_up_to_one_lamp() {
    let lamp = |x: f32| Lamp {
        panel: [0; 2],
        at: [x, 0., 0.],
        color: [255; 3],
        level: 14,
        side: [0; 3],
    };
    let mut roster = Roster {
        near: vec![(3., lamp(3.)), (20., lamp(20.)), (45., lamp(45.))],
        ..Default::default()
    };
    roster.held[2] = Some(Held {
        lamp: lamp(3.),
        fade: 0.25,
        drawn: true,
        casters: Casters::default(),
    });
    let mut list = [Entry::zeroed(); 8];
    roster.rest(&mut list);
    let parts = list.map(|e| e.color[3]);
    assert_eq!(parts[..4], [0.75, 1., 0.5, 0.]);
    assert_eq!(roster.entries()[2].color[3] + parts[0], 1.);
    // 图还没画好的灯全由清单算。
    roster.held[2].as_mut().unwrap().drawn = false;
    roster.rest(&mut list);
    assert_eq!(list[0].color[3], 1.);
}

#[test]
fn coloured_lamps_are_as_bright_as_fire() {
    let lamp = |color| Lamp {
        panel: [0; 2],
        at: [0.; 3],
        color,
        level: 14,
        side: [0; 3],
    };
    let luma = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
    let (fire, green) = (tint(&lamp([255; 3])), tint(&lamp([40, 255, 60])));
    assert!(fire.x > 2.5 * fire.z);
    assert!(green.y > 4. * green.x);
    assert!((luma(fire) - luma(green)).abs() < 0.01);
}

#[test]
fn recoloured_lamps_can_reuse_a_map_but_coincident_lights_keep_their_own_slots() {
    use crate::voxel::{chunk_table::GpuChunk, lamp_maps::cube};

    let mut table = ChunkTable::default();
    let mut roster = Roster::default();
    let projections = cube::projections();
    let red = Lamp {
        panel: [0; 2],
        at: [2.; 3],
        color: [240, 40, 60],
        level: 14,
        side: [0; 3],
    };
    let green = Lamp {
        color: [40, 240, 60],
        ..red
    };
    let lights = |lamps| GpuChunk {
        lamps,
        ..Default::default()
    };

    table.insert([0; 3], lights(vec![red]));
    let first = roster.choose(&table, Vec3::ZERO, &projections);
    assert_eq!(first.len(), 1);
    let (old, mask) = first[0];
    assert_eq!(mask, ALL_FACES);
    roster.held[old].as_mut().unwrap().recorded();

    table.insert([0; 3], lights(vec![green]));
    assert!(roster.choose(&table, Vec3::ZERO, &projections).is_empty());
    assert_eq!(roster.held[old].as_ref().unwrap().lamp, green);
    assert_eq!(roster.entries()[old].color[..3], tint(&green).to_array());

    table.insert([0; 3], lights(vec![red, green]));
    let again = roster.choose(&table, Vec3::ZERO, &projections);
    assert_eq!(again.len(), 1);
    let (other, mask) = again[0];
    assert_eq!(mask, ALL_FACES);
    assert_ne!(old, other);
    assert_eq!(roster.held[old].as_ref().unwrap().lamp, green);
    assert_eq!(roster.held[other].as_ref().unwrap().lamp, red);

    table.insert([0; 3], lights(vec![green]));
    assert!(roster.choose(&table, Vec3::ZERO, &projections).is_empty());
    assert!(roster.held[other].is_none());
    table.remove(&[0; 3]);
    assert!(roster.choose(&table, Vec3::ZERO, &projections).is_empty());
    assert!(roster.held.iter().all(Option::is_none));
}
