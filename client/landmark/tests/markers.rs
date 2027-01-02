//! 交接时完整让位、返回时重建、替换和卸载后撤下旧编号。
use glam::DVec3;
use mw_landmark::Markers;
use mw_scene::voxel::vertex::flags;
use mw_stream::SlotMap;
use mw_world::{BlockDef, Chunk, ChunkPos, LocalPos, Registry, World};
use std::sync::Arc;

fn observe(markers: &mut Markers, world: &mut World, registry: &Registry) {
    let events = world.drain_events();
    markers.observe(world, registry, &events, |_| false);
}

#[test]
fn beams_yield_to_real_chunks_and_are_removed_on_unload() {
    let mut registry = Registry::new();
    let beacon = registry
        .register(BlockDef::solid("base:beacon", 2))
        .unwrap();
    let mut markers = Markers::default();
    let mut world = World::new();
    let source = ChunkPos::new(1 << 29, 5, -(1 << 29));
    let mut block = Chunk::default();
    block.set(LocalPos::new(2, 14, 7), beacon);
    world.insert_chunk(source, block);
    observe(&mut markers, &mut world, &registry);
    let slots: SlotMap = Arc::new(|v| v as u16);
    let p = source.origin();
    let eye = DVec3::new(p.x as f64 - 450., p.y as f64, p.z as f64);
    assert!(markers.reach(eye, 600.) > 450.);
    let first = markers.frame(eye, 600., &slots, |_| false).pop().unwrap();
    assert_eq!(first.meshes.len(), 4);
    assert!(first.meshes.iter().all(|m| m.opaque.is_valid()
        && m.opaque
            .vertices
            .iter()
            .all(|v| v.flags & flags::EMISSIVE != 0 && v.tile == 2)));
    assert!(markers.frame(eye, 600., &slots, |_| false)[0]
        .meshes
        .is_empty());
    let clipped = markers.frame(eye, 600., &slots, |c| c.y == source.y + 1);
    assert_eq!(clipped[0].removed, [[0, 1, 0]]);
    assert!(markers.frame(eye, 600., &slots, |c| c == source).is_empty());
    assert_eq!(markers.take_gone(), [first.id]);
    assert_eq!(
        markers.frame(eye, 600., &slots, |_| false)[0].meshes.len(),
        4
    );
    assert!(markers.frame(eye, 200., &slots, |_| false).is_empty());
    assert_eq!(markers.take_gone(), [first.id]);
    assert_eq!(markers.reach(eye, 200.), 0.);
    markers.frame(eye, 600., &slots, |_| false);
    world.remove_chunk(source);
    observe(&mut markers, &mut world, &registry);
    assert_eq!(markers.take_gone(), [first.id]);
    assert!(markers.frame(eye, 600., &slots, |_| false).is_empty());
    assert!(markers.withdraw().is_empty());
}

#[test]
fn departure_keeps_only_the_summary_until_the_fog_or_world_change() {
    let mut registry = Registry::new();
    let beacon = registry
        .register(BlockDef::solid("base:beacon", 1))
        .unwrap();
    let mut markers = Markers::default();
    let mut world = World::new();
    let source = ChunkPos::new(25, 0, 0);
    let mut block = Chunk::default();
    block.set(LocalPos::new(0, 1, 0), beacon);
    let slots: SlotMap = Arc::new(|t| t as u16);
    for pass in 0..4 {
        world.insert_chunk(source, block.clone());
        observe(&mut markers, &mut world, &registry);
        assert!(markers
            .frame(DVec3::ZERO, 600., &slots, |_| true)
            .is_empty());
        if pass == 3 {
            world.insert_chunk(source, Chunk::default());
        }
        world.remove_chunk(source);
        let events = world.drain_events();
        markers.observe(&world, &registry, &events, |at| at == source);
        if pass == 3 {
            assert!(markers
                .frame(DVec3::ZERO, 600., &slots, |_| false)
                .is_empty());
            break;
        }
        let id = markers.frame(DVec3::ZERO, 600., &slots, |_| false)[0].id;
        match pass {
            0 => {
                assert!(markers
                    .frame(DVec3::ZERO, 100., &slots, |_| false)
                    .is_empty());
            }
            1 => {
                world.insert_chunk(source, Chunk::default());
                observe(&mut markers, &mut world, &registry);
            }
            _ => {
                assert_eq!(markers.withdraw(), [id]);
            }
        }
        if pass != 2 {
            assert_eq!(markers.take_gone(), [id]);
        }
        assert!(markers
            .frame(DVec3::ZERO, 600., &slots, |_| false)
            .is_empty());
    }
}

#[test]
fn a_cluster_has_one_marker_and_replacement_clears_it() {
    let mut registry = Registry::new();
    let bench = registry
        .register(BlockDef::solid("base:workbench", 3))
        .unwrap();
    let mut markers = Markers::default();
    let mut world = World::new();
    let source = ChunkPos::new(3, 0, 5);
    let slots: SlotMap = Arc::new(|v| v as u16);
    let mut chunk = Chunk::default();
    for n in 0..3 {
        chunk.set(LocalPos::new(n + 1, 1, 0), bench);
    }
    world.insert_chunk(source, chunk.clone());
    observe(&mut markers, &mut world, &registry);
    assert!(markers
        .frame(DVec3::ZERO, 500., &slots, |_| false)
        .is_empty());
    chunk.set(LocalPos::new(4, 1, 0), bench);
    world.insert_chunk(source, chunk);
    observe(&mut markers, &mut world, &registry);
    let draws = markers.frame(DVec3::ZERO, 500., &slots, |_| false);
    assert_eq!(draws.len(), 1);
    assert_eq!(draws[0].meshes.len(), 1);
    let id = draws[0].id;
    assert_eq!(markers.withdraw(), [id]);
    assert_eq!(
        markers.frame(DVec3::ZERO, 500., &slots, |_| false)[0].id,
        id
    );
    world.insert_chunk(source, Chunk::default());
    observe(&mut markers, &mut world, &registry);
    assert_eq!(markers.take_gone(), [id]);
    assert_eq!(markers.reach(DVec3::ZERO, 500.), 0.);
}
