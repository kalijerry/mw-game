//! 连续编辑时用全表扫描核对各面实际需要的重画和绘制槽位。
use crate::voxel::lamp_maps::{cube, pick::Roster};
use crate::voxel::{
    arena::Slice,
    chunk_table::{ChunkTable, GpuChunk},
    select,
};
use glam::{Mat4, Vec3};
use mw_scene::voxel::{lamps::Lamp, Frustum};

#[test]
fn cached_faces_follow_full_scan_through_moves_replacements_and_removals() {
    for (high, x) in [(false, 8.), (false, 1.), (true, 1.)] {
        check_sequence(high, x);
    }
}

fn check_sequence(high: bool, x: f32) {
    let base = if high { 524_288 } else { 0 };
    let lamp = Lamp {
        at: [x, 8., 8.],
        level: 15,
        color: [255; 3],
        panel: [0; 2],
        side: [0; 3],
    };
    let at = Vec3::from(lamp.at) + Vec3::Y * (base * 16) as f32;
    let faces = cube::projections();
    let mut roster = Roster::default();
    let mut table = ChunkTable::default();
    table.insert(
        [0, base, 0],
        GpuChunk {
            lamps: vec![lamp],
            ..Default::default()
        },
    );
    let mut previous: [Vec<u64>; 6] = Default::default();
    let mut check = |table: &ChunkTable, step: u64| {
        let eye = at + Vec3::X * ((step % 5) as f32 * 0.125);
        let due = roster.choose(table, eye, &faces);
        let held = roster.held.iter_mut().flatten().next().unwrap();
        let mut dirty = 0u8;
        for (k, face) in faces.iter().enumerate() {
            let sees = Frustum::from_view_proj(*face * Mat4::from_translation(-at));
            let mut expected = Vec::new();
            for slot in 0..table.len() as u32 {
                let [x, y, z, _] = table.origins()[slot as usize];
                let (low, high) = select::mesh_box([x, y, z]);
                if table.chunk(slot).opaque.is_some()
                    && at.clamp(low.into(), high.into()).distance(at) <= 16.
                    && sees.intersects_aabb(low, high)
                {
                    expected.push(slot);
                }
            }
            let mut actual: Vec<_> = held.casters.visible(k).collect();
            actual.sort_unstable();
            assert_eq!(actual, expected, "step {step}, face {k}");
            // 每次放入网格都给独立修订号，排序后与槽位搬移无关。
            let mut revisions: Vec<_> = expected.iter().map(|&s| table.chunk(s).revision).collect();
            revisions.sort_unstable();
            if step == 0 || previous[k] != revisions {
                dirty |= 1 << k;
            }
            previous[k] = revisions;
        }
        assert_eq!(due.len(), usize::from(dirty != 0), "step {step}");
        if let Some(&(_, mask)) = due.first() {
            assert_eq!(mask, dirty, "step {step}");
            held.recorded();
        }
    };
    table.insert([9; 3], GpuChunk::default());
    check(&table, 0);
    let solid = |revision| GpuChunk {
        revision,
        opaque: Some(Slice {
            page: 0,
            base_vertex: 0,
            vertex_count: 4,
        }),
        ..Default::default()
    };
    for (i, mut key) in [[1, 0, 0], [0, 0, -1], [-1, 1, 0], [1, 1, 1], [7, 0, 0]]
        .into_iter()
        .enumerate()
    {
        key[1] += base;
        let step = 1 + i as u64 * 5;
        table.insert(key, GpuChunk::default());
        check(&table, step);
        table.insert(key, solid(step));
        check(&table, step + 1);
        table.insert(key, solid(step + 1));
        check(&table, step + 2);
        table.remove(&key);
        table.insert([0, base - 1, 0], solid(step + 2));
        check(&table, step + 3);
        check(&table, step + 4);
    }
    // 去掉远处区块，末尾的投影体回填空位；随后原位换成空网格。
    table.remove(&[9; 3]);
    check(&table, 26);
    table.insert([0, base - 1, 0], GpuChunk::default());
    check(&table, 27);
}

#[test]
fn crossing_the_eighth_lamp_reuses_seven_maps_and_preserves_light_weights() {
    use crate::voxel::lamp_maps::pick::Entry;
    use bytemuck::Zeroable;

    let mut table = ChunkTable::default();
    let lamps = (0..9)
        .map(|x| Lamp {
            at: [x as f32, 0., 0.],
            level: 14,
            color: [255; 3],
            panel: [0; 2],
            side: [0; 3],
        })
        .collect();
    table.insert(
        [0; 3],
        GpuChunk {
            lamps,
            ..Default::default()
        },
    );
    let mut roster = Roster::default();
    let faces = cube::projections();
    let first = roster.choose(&table, Vec3::ZERO, &faces);
    assert_eq!(first.len(), 8);
    for (slot, _) in first {
        roster.held[slot].as_mut().unwrap().recorded();
    }
    let slot = roster
        .held
        .iter()
        .position(|h| h.as_ref().unwrap().lamp.at[0] == 0.)
        .unwrap();
    let eye = Vec3::X * 8.;
    assert_eq!(roster.choose(&table, eye, &faces), [(slot, 0x3f)]);
    assert_eq!(roster.entries()[slot].color[3], 0.);
    let mut list = [Entry::zeroed(); 56];
    roster.rest(&mut list);
    assert_eq!(list[0].at[0], 8.);
    assert_eq!(list[0].color[3], 1.);
    roster.held[slot].as_mut().unwrap().recorded();
    assert!(roster.choose(&table, eye, &faces).is_empty());
    let mut rest = [Entry::zeroed(); 56];
    roster.rest(&mut rest);
    let mut weights = [0.; 9];
    for entry in roster.entries().into_iter().chain(rest) {
        weights[entry.at[0] as usize] += entry.color[3];
    }
    assert_eq!(weights, [1.; 9]);
}
