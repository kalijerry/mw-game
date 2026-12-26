//! 灯影的局部筛选与旧的逐面遍历对照。只数工作量，不按耗时判定。
use super::*;
use crate::voxel::lamp_maps::{cube, pick::Roster};
use crate::voxel::{arena::Slice, chunk_table::GpuChunk};
use glam::Mat4;

fn chunk(revision: u64) -> GpuChunk {
    GpuChunk {
        revision,
        opaque: Some(Slice {
            page: 0,
            base_vertex: 0,
            vertex_count: 4,
        }),
        ..Default::default()
    }
}

fn lamp(at: [f32; 3], level: u8) -> Lamp {
    Lamp {
        panel: [0; 2],
        at,
        level,
        color: [255; 3],
        side: [0; 3],
    }
}

fn compare(table: &ChunkTable, lamp: Lamp) {
    let mut casters = Casters::default();
    casters.update(table, &lamp);
    let at = Vec3::from(lamp.at);
    for face in cube::projections() {
        let sees = Frustum::from_view_proj(face * Mat4::from_translation(-at));
        let mut actual: Vec<_> = casters.visible(&sees).collect();
        actual.sort_unstable();
        let reference: Vec<_> = (0..table.len() as u32)
            .filter(|&slot| {
                let [x, y, z, _] = table.origins()[slot as usize];
                let (low, high) = select::mesh_box([x, y, z]);
                let nearest = at.clamp(low.into(), high.into());
                nearest.distance(at) <= f32::from(lamp.level) + 1.
                    && sees.intersects_aabb(low, high)
                    && table.chunk(slot).opaque.is_some()
            })
            .collect();
        assert_eq!(actual, reference, "{lamp:?} {face:?}");
    }
}

#[test]
fn all_faces_match_the_linear_scan_including_tangencies() {
    let mut table = ChunkTable::default();
    for z in -8..=8 {
        for y in -8..=8 {
            for x in -8..=8 {
                table.insert([x, y, z], chunk(1));
            }
        }
    }
    // 灯在八块交界，半径 15 加上越界的 1，六个方向都恰好碰到再外一层。
    let mut casters = Casters::default();
    casters.update(&table, &lamp([0.; 3], 14));
    assert_eq!(6 * table.len(), 29_478);
    assert_eq!(keys(Vec3::ZERO, 15.).count(), 64);
    assert_eq!(casters.near.len(), 8 + 6 * 4);
    compare(&table, lamp([0.; 3], 14));
    table.remove(&[0; 3]);
    table.insert([-1; 3], GpuChunk::default());
    for level in [1, 7, 14, 15] {
        for at in [
            [-32., 0., 16.],
            [8.5, -16.15, 32.15],
            [-1., -1., -1.],
            [1., 1., 1.],
        ] {
            compare(&table, lamp(at, level));
        }
    }
}

#[test]
fn moving_a_slot_is_free_but_edits_to_overhanging_geometry_invalidate_the_map() {
    let mut table = ChunkTable::default();
    let mut casters = Casters::default();
    let lamp = lamp([0.; 3], 14);
    let touch = [-2, 0, 0];
    table.insert([9; 3], chunk(1));
    table.insert(touch, chunk(2));
    let drawn = casters.update(&table, &lamp);
    assert_eq!(casters.near[0].slot, 1);
    table.remove(&[9; 3]);
    assert_eq!(casters.update(&table, &lamp), drawn);
    assert_eq!(casters.near[0].slot, 0);
    table.insert(touch, chunk(3));
    let changed = casters.update(&table, &lamp);
    assert_ne!(changed, drawn);
    table.remove(&touch);
    assert_ne!(casters.update(&table, &lamp), changed);
    assert!(casters.near.is_empty());
}

#[test]
fn deferred_updates_survive_unchanged_frames_and_lamp_slot_moves() {
    let mut table = ChunkTable::default();
    let mut roster = Roster::default();
    let lights = |revision| GpuChunk {
        lamps: (0..3).map(|x| lamp([x as f32, 6., 6.], 14)).collect(),
        ..chunk(revision)
    };
    let draw = |roster: &mut Roster, table: &ChunkTable| {
        let due = roster.choose(table, Vec3::ZERO);
        for &(slot, stamp) in &due {
            roster.held[slot].as_mut().unwrap().drawn = Some(stamp);
        }
        due.len()
    };
    table.insert([8; 3], chunk(1));
    table.insert([0; 3], lights(1));
    assert_eq!(draw(&mut roster, &table), 3);
    table.remove(&[8; 3]);
    assert_eq!(draw(&mut roster, &table), 0);
    table.insert([0; 3], lights(2));
    assert_eq!(draw(&mut roster, &table), 2);
    assert_eq!(draw(&mut roster, &table), 1);
    assert_eq!(draw(&mut roster, &table), 0);
    // 走出范围再走回时没有任何区块变更，但占图的灯要重新选。
    assert!(roster.choose(&table, Vec3::splat(100.)).is_empty());
    assert!(roster.held.iter().all(Option::is_none));
    assert_eq!(draw(&mut roster, &table), 3);
    table.insert([0; 3], chunk(3));
    assert_eq!(draw(&mut roster, &table), 0);
    assert!(roster.held.iter().all(Option::is_none));
}
