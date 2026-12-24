//! 从 `select_tests` 拆出：`unchanged_view_is_reused_and_every_change_is_noticed`、`replacing_keeps_the_slot_and_removal_moves_only_the_last`、`distant_changes_are_written_as_separate_ranges` 等。

use super::*;

#[test]
fn unchanged_view_is_reused_and_every_change_is_noticed() {
    let (mut rig, mut rng) = (Rig::new(), Rng(7));
    field(&mut rig, &mut rng);
    let (eye, vp) = (Vec3::ZERO, camera(Vec3::ZERO, 0.));
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    assert_eq!(rig.update(vp, eye), Change::Same);

    // 极小的转头不改变可见集合，计划照旧可用。
    let turned = camera(eye, 1e-5);
    assert_eq!(rig.update(turned, eye), Change::Same);
    rig.check(turned, eye);

    // 相机挪动后远近变了，即使可见集合相同也要重排。
    let moved = Vec3::new(0.01, 0., 0.);
    assert_eq!(rig.update(camera(moved, 0.), moved), Change::Rebuilt);
    rig.check(camera(moved, 0.), moved);

    // 换网格、卸载、加载。
    rig.update(vp, eye);
    rig.put([0, 0, -2], 3, 4);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
    rig.table.remove(&[0, 0, -2]);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
    rig.put([0, 0, -2], 2, 0);
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);

    // 全部卸载。
    for key in rig.table.keys().to_vec() {
        rig.table.remove(&key);
    }
    assert!(rig.table.is_empty());
    assert_eq!(rig.update(vp, eye), Change::Rebuilt);
    rig.check(vp, eye);
}

#[test]
fn replacing_keeps_the_slot_and_removal_moves_only_the_last() {
    let mut rig = Rig::new();
    for x in 0..5 {
        rig.put([x, 0, 0], 1, 0);
    }
    assert_eq!(rig.table.take_dirty(), vec![0..5]);
    rig.put([2, 0, 0], 3, 1);
    assert_eq!(rig.table.take_dirty(), vec![], "原位替换不动原点");
    rig.table.remove(&[1, 0, 0]);
    assert_eq!(rig.table.keys()[1], [4, 0, 0]);
    assert_eq!(rig.table.take_dirty(), vec![1..2]);
    rig.table.remove(&[3, 0, 0]);
    assert_eq!(rig.table.take_dirty(), vec![], "删末尾不用补位");
    assert!(rig.table.remove(&[3, 0, 0]).is_none());
}

#[test]
fn distant_changes_are_written_as_separate_ranges() {
    let mut rig = Rig::new();
    for x in 0..500 {
        rig.put([x, 0, 0], 1, 0);
    }
    assert_eq!(rig.table.take_dirty(), vec![0..500]);
    // 卸载改前面的槽位，加载写在末尾；挨得近的 100 和 103 并成一段。
    for x in [5, 100, 103] {
        rig.table.remove(&[x, 0, 0]);
    }
    rig.put([900, 0, 0], 1, 0);
    assert_eq!(rig.table.take_dirty(), vec![5..6, 100..104, 497..498]);
}

#[test]
fn a_mesh_beyond_sixteen_bit_indices_is_split_and_fully_covered() {
    let quads = 40_000;
    let big = |page| Slice {
        page,
        base_vertex: 1000,
        vertex_count: quads * 4,
    };
    let mut rig = Rig::new();
    rig.put([0, 0, -1], 3, 2);
    rig.table.insert(
        [0, 0, -2],
        GpuChunk {
            sheets: Default::default(),
            revision: 1,
            opaque: Some(big(2)),
            faces: FaceGroups::whole(quads),
            translucent: Some(big(1)),
            lamps: Vec::new(),
        },
    );
    rig.update(camera(Vec3::ZERO, 0.), Vec3::ZERO);
    for plan in [&rig.selection.opaque, &rig.selection.translucent] {
        let total: u32 = plan.runs.iter().map(|r| r.cmd_count).sum();
        assert_eq!((plan.cmds.len(), total), (4, 4), "小网格一条，大网格三条");
        let mut next = 1000;
        for c in plan.cmds.iter().filter(|c| c.index_count > 6) {
            assert_eq!((c.first_index, c.base_vertex), (0, next));
            next += c.index_count as i32 / 6 * 4;
        }
        assert_eq!(next, 1000 + quads as i32 * 4);
    }
}
