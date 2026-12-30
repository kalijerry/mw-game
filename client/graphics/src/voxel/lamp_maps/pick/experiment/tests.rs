//! 验证转镜后换图、持续静止复用，以及灯消失时的亮度分配。
use super::*;
use crate::voxel::{chunk_table::GpuChunk, lamp_maps::cube};
use bytemuck::Zeroable;

fn lamp(at: [f32; 3], level: u8) -> Lamp {
    Lamp {
        at,
        level,
        color: [255; 3],
        side: [0; 3],
        panel: [0; 2],
    }
}

fn camera(direction: Vec3) -> Mat4 {
    Mat4::perspective_rh(1., 1.5, 0.035, 200.) * Mat4::look_to_rh(Vec3::ZERO, direction, Vec3::Y)
}

fn frames(roster: &mut Roster, table: &ChunkTable, toward: Vec3, count: usize) -> usize {
    let faces = cube::projections();
    let mut drawn = 0;
    for _ in 0..count {
        let jobs = roster.choose_with_view(table, Vec3::ZERO, &faces, Some(camera(toward)));
        drawn += jobs.len();
        for (slot, _) in jobs {
            roster.held[slot].as_mut().unwrap().recorded();
        }
    }
    drawn
}

#[test]
fn turning_in_place_promotes_visible_lamps_and_retains_equally_near_lights() {
    let near = [
        lamp([0., 1., 0.], 13),
        lamp([0., 1., 0.], 14),
        lamp([0., 1., 0.], 15),
    ];
    let lights = |directions: &[f32]| {
        near.into_iter()
            .chain(
                directions
                    .iter()
                    .flat_map(|&z| (11..=15).map(move |l| lamp([0., 0., z], l))),
            )
            .collect()
    };
    let mut table = ChunkTable::default();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps: lights(&[-20., 20.]),
            ..Default::default()
        },
    );
    let mut roster = Roster::default();
    let distant_slots = |roster: &Roster, z: f32| {
        roster
            .held
            .iter()
            .flatten()
            .filter(|h| h.lamp.at[2] == z)
            .count()
    };
    assert_eq!(frames(&mut roster, &table, Vec3::Z, 12), LAMPS);
    assert_eq!(distant_slots(&roster, 20.), LAMPS - near.len());
    assert_eq!(frames(&mut roster, &table, Vec3::Z, 16), 0);
    frames(&mut roster, &table, Vec3::NEG_Z, 8);
    assert_eq!(distant_slots(&roster, -20.), LAMPS - near.len());
    for lamp in near {
        assert!(roster
            .held
            .iter()
            .flatten()
            .any(|h| h.lamp == lamp && h.drawn));
    }

    table.insert(
        [0; 3],
        GpuChunk {
            lamps: lights(&[20.]),
            ..Default::default()
        },
    );
    frames(&mut roster, &table, Vec3::NEG_Z, 1);
    assert_eq!(distant_slots(&roster, -20.), 0);
    let mut rest = [super::super::Entry::zeroed(); MORE];
    roster.rest(&mut rest);
    assert!(roster
        .entries()
        .iter()
        .chain(&rest)
        .all(|entry| entry.at[2] != -20.));
}

#[test]
fn shadows_and_fallback_share_the_original_cutoff_weight() {
    let mut roster = Roster::default();
    let mut table = ChunkTable::default();
    let lamps = (0..60)
        .map(|i| lamp([0., 0., 10. + i as f32 * 0.0625], 12))
        .collect();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps,
            ..Default::default()
        },
    );
    frames(&mut roster, &table, Vec3::Z, 2);
    let mut rest = [super::super::Entry::zeroed(); MORE];
    roster.rest(&mut rest);
    let mut weights = [0.; 60];
    for entry in roster.entries().into_iter().chain(rest) {
        if entry.color[3] > 0. {
            let i = ((entry.at[2] - 10.) / 0.0625) as usize;
            weights[i] += entry.color[3];
        }
    }
    for (i, total) in weights.iter().enumerate() {
        let expected = ((56. - i as f32) * 0.0625 / FADE).max(0.);
        assert!(
            (total - expected).abs() < 0.00001,
            "{i}: {total} / {expected}"
        );
    }
}

#[test]
fn exploration_rotates_one_visible_candidate_without_displacing_near_lights() {
    let mut selector = Selector::default();
    let camera = Camera {
        eye: Vec3::ZERO,
        projection: camera(Vec3::Z),
    };
    let candidates: Vec<_> = (0..=LAMPS)
        .map(|i| Candidate {
            lamp: lamp([0., 0., 1. + i as f32], 14),
            part: 1.,
        })
        .collect();
    selector.select(camera, &candidates);
    let old = selector.planned;
    let unused = candidates
        .iter()
        .find(|c| !old.contains(&Some(c.lamp)))
        .unwrap();
    selector.frame = EXPLORE_EVERY;
    selector.select(camera, &candidates);
    assert!(selector.planned.contains(&Some(unused.lamp)));
    assert_eq!(selector.planned[..4], old[..4]);
    assert_eq!(
        selector
            .planned
            .iter()
            .filter(|lamp| !old.contains(lamp))
            .count(),
        1
    );
}
