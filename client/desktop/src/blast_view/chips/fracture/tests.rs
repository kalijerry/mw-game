//! 用实际网格检查训练场断面，不依赖窗口或原生碎块库。
use super::*;

fn draw(shape: Shape, turn: Quat) -> Vec<ChunkVertex> {
    let mut mesh = ChunkMesh::default();
    shape.draw(&mut mesh, Vec3::ZERO, 1., (5, 9), turn, [1, 2, 3, 4, 5, 6]);
    assert_eq!(mesh.opaque.indices.len(), 36);
    assert_eq!(mesh.opaque.vertices.len(), 24);
    mesh.opaque.vertices
}

#[test]
fn only_explicit_switch_changes_nearby_geometry() {
    for value in [None, Some(""), Some("0"), Some("true"), Some("1")] {
        let mut budget = Budget::with_switch(DVec3::X, enabled_for(value));
        let cube = draw(budget.shape(4, Vec3::X * 18.), Quat::IDENTITY);
        assert!(cube.iter().all(|v| v.pos[1].abs() == 1.));
        let near = draw(budget.shape(4, Vec3::X * 17.), Quat::IDENTITY);
        assert_eq!(near != cube, value == Some("1"));
    }
}

#[test]
fn cut_edges_match_after_rotation_and_keep_material_and_light() {
    let mut budget = Budget::with_switch(DVec3::ZERO, true);
    let turn = Quat::from_rotation_z(0.7);
    let vertices = draw(budget.shape(4, Vec3::ZERO), turn);
    assert_eq!(vertices, draw(budget.shape(4, Vec3::ZERO), turn));
    let normal = turned_normal(turn * Vec3::new(0.55, 1., 0.));
    for v in &vertices[8..12] {
        assert_eq!((v.tile, v.block_light, v.sky_light), (3, 85, 153));
        assert_eq!(v.normal, normal);
        assert_eq!(vertices.iter().filter(|w| w.pos == v.pos).count(), 3);
    }
}

#[test]
fn a_new_scene_has_its_own_budget() {
    let collect = || {
        let mut budget = Budget::with_switch(DVec3::ZERO, true);
        (1..=40)
            .filter(|&id| {
                let mesh = draw(budget.shape(id, Vec3::ZERO), Quat::IDENTITY);
                mesh.iter().any(|v| v.pos[1].abs() < 0.2)
            })
            .collect::<Vec<_>>()
    };
    let first = collect();
    assert_eq!(first, (1..=32).collect::<Vec<_>>());
    assert_eq!(collect(), first);
}
