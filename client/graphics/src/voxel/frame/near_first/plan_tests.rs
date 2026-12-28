//! 从实际可见集合重建批计划，核对分段、长面与边框计划的复用条件。
use super::{band_counts, near_first};
use crate::voxel::arena::Slice;
use crate::voxel::batch::{BatchPlan, DrawIndexedIndirectArgs};
use crate::voxel::chunk_table::{ChunkTable, GpuChunk, Sheets};
use crate::voxel::facing::FaceGroups;
use crate::voxel::quads;
use crate::voxel::select::{distance_sq, Change, Selection};
use glam::{Mat4, Vec3};
use std::cell::Cell;

#[test]
fn every_band_can_be_empty_or_end_on_an_odd_command() {
    let distances = [0., 2304., 12544., 57600.];
    // 各段取 0 到 4 条，覆盖空段、奇偶页长与连续重复实例。
    for mut code in 0..625 {
        let expected: [u32; 4] = [(); 4].map(|_| {
            let n = code % 5;
            code /= 5;
            n
        });
        let mut cmds = Vec::new();
        for (slot, n) in expected.into_iter().enumerate() {
            for _ in 0..n {
                cmds.push(DrawIndexedIndirectArgs {
                    first_instance: slot as u32,
                    ..Default::default()
                });
            }
        }
        assert_eq!(band_counts(&cmds, &|s| distances[s as usize]), expected);
    }
}

#[test]
fn whole_pages_outside_a_cut_need_only_the_endpoints() {
    let cmds: Vec<_> = (0..4096)
        .map(|first_instance| DrawIndexedIndirectArgs {
            first_instance,
            ..Default::default()
        })
        .collect();
    for (band, start) in [0., 2304., 12544., 57600.].into_iter().enumerate() {
        let calls = Cell::new(0);
        let counts = band_counts(&cmds, &|slot| {
            calls.set(calls.get() + 1);
            start + slot as f32 * 0.5
        });
        assert_eq!(counts[band], 4096);
        assert!(calls.get() <= 2);
    }
}

fn expanded(plan: &BatchPlan) -> Vec<(u32, u32)> {
    plan.runs
        .iter()
        .flat_map(|r| (r.first_cmd..r.first_cmd + r.cmd_count).map(move |i| (r.page, i)))
        .collect()
}

#[test]
fn camera_motion_and_page_replacement_preserve_indirect_slots() {
    let mut table = ChunkTable::default();
    let mut seen = Selection::default();
    let quads = quads::MAX_QUADS * 2 + 1;
    let chunk = |page, clear| {
        let mesh = Slice {
            page,
            base_vertex: 0,
            vertex_count: quads * 4,
        };
        GpuChunk {
            opaque: Some(mesh),
            faces: FaceGroups::whole(quads),
            translucent: Some(mesh),
            sheets: Sheets {
                wet: true,
                clear,
                ..Default::default()
            },
            ..Default::default()
        }
    };
    for z in 1..=20 {
        table.insert([0, 0, -z], chunk(if z % 2 == 0 { 7 } else { 2 }, false));
    }
    let mut check = |table: &ChunkTable, eye: Vec3, dir: Vec3, clear: bool| {
        let vp = Mat4::perspective_rh(1.1, 1.6, 0.05, 640.) * Mat4::look_to_rh(eye, dir, Vec3::Y);
        assert_eq!(seen.update(table, vp, eye, |_| {}), Change::Rebuilt);
        let distance = |slot| distance_sq(table, slot, eye);
        let plan = &mut seen.opaque;
        assert_eq!(plan.cmds.is_empty(), dir == Vec3::Z);
        let cmds = plan.cmds.clone();
        let mut expected = expanded(plan);
        expected.sort_by_key(|&(_, i)| {
            let d = distance(cmds[i as usize].first_instance);
            [2304., 12544., 57600.]
                .into_iter()
                .filter(|&c| d >= c)
                .count()
        });
        near_first(plan, distance);
        assert_eq!(plan.cmds, cmds);
        assert_eq!(expanded(plan), expected);
        assert_eq!(seen.sheets(table).clear, clear);
        assert_eq!(!seen.frames.cmds.is_empty(), clear);
        assert_eq!(seen.update(table, vp, eye, |_| {}), Change::Same);
        assert_eq!(expanded(&seen.opaque), expected);
    };
    let eye = Vec3::splat(8.);
    check(&table, eye, Vec3::NEG_Z, false);
    table.insert([0, 0, -7], chunk(30, true));
    check(&table, eye, Vec3::NEG_Z, true);
    check(&table, eye, Vec3::Z, false);
    check(&table, eye - Vec3::Z * 16., Vec3::NEG_Z, true);
    table.remove(&[0, 0, -7]);
    check(&table, eye, Vec3::NEG_Z, false);
}
