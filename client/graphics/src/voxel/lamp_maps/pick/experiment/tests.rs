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
fn stationary_overbooked_view_stops_replacing_slots() {
    let lamps = (0..16).map(|i| lamp([0., 0., 6. + i as f32], 15)).collect();
    let mut table = ChunkTable::default();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps,
            ..Default::default()
        },
    );
    let mut roster = Roster::default();
    frames(&mut roster, &table, Vec3::Z, (SETTLE + 4) as usize);
    let before = roster.held.each_ref().map(|h| h.as_ref().map(|h| h.lamp));
    // 无关区块更新不该重新打开收敛窗口。
    table.insert([20, 0, 0], GpuChunk::default());
    assert_eq!(
        frames(&mut roster, &table, Vec3::Z, (2 * EXPLORE_EVERY) as usize),
        0
    );
    assert_eq!(
        roster.held.each_ref().map(|h| h.as_ref().map(|h| h.lamp)),
        before
    );
    assert!(roster.reservoir.unwrap().selector.sampled_at <= 1 + SETTLE);
}

#[test]
fn exploration_only_considers_candidates_with_a_material_gain() {
    let mut selector = Selector::default();
    let mut scores = [0.; MORE];
    scores[..4].copy_from_slice(&[1., 0.1, 1.05, 1.2]);
    assert_eq!(selector.explore(&scores, &[0], 1.1), Some(3));
    assert_eq!(selector.explore(&scores, &[0, 3], 1.1), None);
}

#[test]
fn turn_handoff_conserves_weight_while_replacement_draws_are_deferred() {
    let mut table = ChunkTable::default();
    // 近灯占住保护槽，让镜头后方的灯在预热时只走格网。
    let near = (13..=15).map(|level| lamp([0., 1., 0.], level));
    let distant = [-20., 20.]
        .into_iter()
        .flat_map(|z| (11..=15).map(move |level| lamp([0., 0., z], level)));
    let lamps: Vec<_> = near.chain(distant).collect();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps: lamps.clone(),
            ..Default::default()
        },
    );
    let mut roster = Roster::default();
    assert_eq!(frames(&mut roster, &table, Vec3::Z, 12), LAMPS);
    assert!(roster.entries().iter().all(|entry| entry.at[2] >= 0.));

    let mut previous = vec![0.; lamps.len()];
    for frame in 1..=14 {
        let jobs = roster.choose_with_view(
            &table,
            Vec3::ZERO,
            &cube::projections(),
            Some(camera(Vec3::NEG_Z)),
        );
        assert!(jobs.len() <= 2);
        // 跳过前几帧的绘制，使新灯等够原来的完整淡入时长。
        if frame > 7 {
            for (slot, _) in jobs {
                roster.held[slot].as_mut().unwrap().recorded();
            }
        }
        let mapped = roster.entries();
        let mut rest = [super::super::Entry::zeroed(); MORE];
        roster.rest(&mut rest);
        for (lamp, previous) in lamps.iter().zip(&mut previous) {
            let matches = |entry: &&super::super::Entry| {
                entry.at[..3] == lamp.at && entry.at[3] == f32::from(lamp.level)
            };
            let total: f32 = mapped
                .iter()
                .chain(&rest)
                .filter(matches)
                .map(|entry| entry.color[3])
                .sum();
            assert_eq!(total, 1.);
            if lamp.at[2] < 0. {
                let weight = mapped
                    .iter()
                    .find(matches)
                    .map_or(0., |entry| entry.color[3]);
                if frame <= 7 {
                    assert_eq!(weight, 0.);
                }
                assert!(weight <= *previous + STEP);
                *previous = weight;
            }
        }
    }

    for (lamp, weight) in lamps.iter().zip(previous) {
        if lamp.at[2] < 0. {
            assert_eq!(weight, 1.);
        }
    }
}

#[test]
fn disabling_the_reservoir_restores_legacy_single_cell_lamp_entries() {
    let embedded = Lamp {
        side: [0, 1, 0],
        panel: [1, 1],
        ..lamp([0., 1., 0.], 14)
    };
    let mut table = ChunkTable::default();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps: vec![embedded, embedded],
            ..Default::default()
        },
    );
    let mut roster = Roster::default();
    frames(&mut roster, &table, Vec3::Z, 2);
    let mut rest = [super::super::Entry::zeroed(); MORE];
    roster.rest(&mut rest);
    assert_eq!(
        roster
            .entries()
            .iter()
            .find(|e| e.color[3] > 0.)
            .unwrap()
            .side[3],
        -1.
    );
    assert_eq!(rest.iter().filter(|e| e.color[3] > 0.).count(), 1);
    assert!(roster
        .choose(&table, Vec3::ZERO, &cube::projections())
        .is_empty());
    assert!(roster.reservoir.is_none());
    assert_eq!(
        roster
            .entries()
            .iter()
            .find(|e| e.color[3] > 0.)
            .unwrap()
            .side[3],
        257.
    );
}
