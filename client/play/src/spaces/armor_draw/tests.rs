//! `armor_draw` 单元测试：增量更新、LOD 裁剪、纯接缝叠加层与火花/断缝爆裂线索。

use super::*;
use mw_fleet::CellDamage;
use mw_scene::scene::armor_overlay::ARMOR_FACES;
use mw_world::Coord;

#[test]
fn a_damaged_seam_shows_one_quad() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(11);
    let mut seam_map = BTreeMap::new();
    seam_map.insert(SeamId(5), ([3, 1, 0], 2));
    host.set_seam_map(key, seam_map);

    let mut server = ArmorState::new();
    server.set_seam_damage_q(SeamId(5), 25_000);
    host.sync_state(key, &server, None, None, Placement::REST, [0.0, 1.0]);

    let list = host
        .update_vehicle_overlay(key, Placement::REST, [0.0, 1.0], DVec3::new(3.5, 6.0, 0.5))
        .expect("overlay");
    assert_eq!(list.quad_count(), 1);
    assert_eq!(list.vertices[0].pos[0] as Coord, 3);
    assert_eq!(ARMOR_FACES.len(), 6);
    assert_eq!(
        build::project_strip_axis([0, 0, 1], 2),
        mw_scene::scene::armor_overlay::StripAxis::V
    );
    assert_eq!(
        build::project_strip_axis([1, 0, 0], 2),
        mw_scene::scene::armor_overlay::StripAxis::U
    );
}

#[test]
fn dirty_chunks_come_out_once() {
    let mut host = ArmorDrawHost::default();
    let key = SpaceKey(13);
    let mut server = ArmorState::new();
    server.set_cell_damage(
        [18, 0, 2],
        CellDamage {
            dent_q: -450,
            strain_q: 200,
            normal_offset: [0.0, 1.0, 0.0],
        },
    );
    let dirty = host.sync_state(key, &server, None, None, Placement::REST, [0.0, 1.0]);
    assert!(dirty.contains(&ChunkPos::new(1, 0, 0)));
    let empty = host.sync_state(key, &server, None, None, Placement::REST, [0.0, 1.0]);
    assert!(empty.is_empty());
}
