//! 验证提交前的版本检查、资源复用与坐标变换，普通测试无需加载渲染库。
use super::*;
use glam::{DVec3, Vec3};
use mw_scene::{
    delivery::{Catalog, Changes},
    voxel::{
        parts::{PartFrame, PartRun},
        ChunkMesh, ChunkVertex, MeshPart,
    },
};

const KEY: [i64; 3] = [1 << 34, 1, -(1 << 34)];

fn triangle() -> MeshPart {
    let v = |x, y| ChunkVertex {
        pos: [x, y, 0.],
        normal: 4,
        u: 0,
        v: 0,
        tile: 1,
        block_light: 0,
        sky_light: 255,
        ao: 0,
        flags: 0,
    };
    MeshPart {
        vertices: vec![v(0., 0.), v(1., 0.), v(1., 1.)],
        indices: vec![0, 1, 2],
    }
}
fn mesh(revision: u64) -> Changes {
    Changes {
        meshes: vec![ChunkMesh {
            key: KEY,
            revision,
            opaque: triangle(),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn stale_and_corrupt_batches_are_atomic() {
    let (mut source, mut world) = (Catalog::default(), World::default());
    let first = source.publish(1, mesh(8), Clone::clone);
    assert!(world.apply(&first));
    world.geometry.clear_pending();
    let second = source.publish(1, mesh(9), Clone::clone);
    let mut stale = second.clone();
    stale.changes.meshes[0].revision = 7;
    stale.versions[0].revision = 7;
    assert!(!world.apply(&stale));
    let mut bad = second.clone();
    bad.changes.meshes[0].opaque.indices[0] = 3;
    assert!(!world.apply(&bad));
    assert_eq!(world.stamp, first.stamp);
    assert_eq!(world.geometry.static_bytes, 0);
    assert!(world.apply(&second));
    assert_eq!(world.geometry.static_bytes, 60);
    assert!(!world.apply(&first));
    let gone = source.publish(
        1,
        Changes {
            removed: vec![KEY],
            ..Default::default()
        },
        Clone::clone,
    );
    let new = source.publish(1, mesh(1), Clone::clone);
    assert!(!world.apply(&new));
    assert!(world.apply(&gone));
    assert_eq!(world.resident(), 0);
    let mut late = new.clone();
    late.versions[0].load = 1;
    assert!(!world.apply(&late));
    assert!(world.apply(&new));
    let res = &world.meshes[&(None, KEY)];
    assert_eq!((res.version.revision, res.version.load), (1, 4));
    assert!(world.apply(&source.snapshot()));
    assert!(world.apply(&source.publish(2, mesh(1), Clone::clone)));
    assert!(!world.apply(&first));
}

#[test]
fn far_origin_turn_and_transparent_order_survive_dynamic_instances() {
    let (mut source, mut world, mut draws) =
        (Catalog::default(), World::default(), Draws::default());
    let mut changes = mesh(1);
    changes.meshes[0].translucent = triangle();
    let mut far = changes.meshes[0].clone();
    far.key[2] -= 3;
    far.opaque = Default::default();
    changes.meshes.push(far);
    assert!(world.apply(&source.publish(1, changes, Clone::clone)));
    world.geometry.clear_pending();
    let eye = DVec3::from(KEY.map(|x| x as f64 * 16.)) + DVec3::new(0.125, 0.75, 0.625);
    let mut f = Frame {
        eye,
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        moving: &[],
        revision: 0,
        fov: 75.,
        far: 128.,
    };
    assert_eq!(draws.prepare(&mut world, &f, true), [1., 2.]);
    assert_eq!(f32::from_bits(draws.rows[0][3]), -0.125);
    assert_eq!(f32::from_bits(draws.rows[1][11]), -48.625);
    assert_eq!(f32::from_bits(draws.rows[2][11]), -0.625);
    let first = draws.rows.clone();
    draws.dynamic.push(ChunkMesh {
        key: KEY,
        translucent: triangle(),
        ..Default::default()
    });
    assert_eq!(draws.prepare(&mut world, &f, true), [1., 3.]);
    f.forward = Vec3::X;
    assert_eq!(draws.prepare(&mut world, &f, true), [1., 2.]);
    assert_eq!(draws.rows, first);
    assert_eq!(world.geometry.static_bytes, 0);
    assert_eq!(world.geometry.moving_bytes, 72);
    let base = f.eye;
    f.eye += DVec3::new(0.125, -0.125, 0.25);
    draws.prepare(&mut world, &f, true);
    assert_eq!(draws.rows, first);
    assert_eq!(draws.shift, Vec3::new(-0.125, 0.125, -0.25));
    f.eye = base + DVec3::Z * 17.;
    draws.prepare(&mut world, &f, true);
    assert_eq!(draws.shift, Vec3::ZERO);
    assert_eq!(f32::from_bits(draws.rows[1][11]), -65.625);
    assert_eq!(world.geometry.static_bytes, 0);
}

#[test]
fn machine_library_uploads_only_referenced_shapes_once() {
    let (mut pool, mut draws) = (geometry::Geometry::default(), Draws::default());
    let shapes = vec![triangle(); 64];
    let mut frame = PartFrame::default();
    draws.poses(&mut pool, &shapes, &frame);
    assert_eq!(pool.static_bytes, 0);
    frame.runs.push(PartRun {
        shape: 41,
        count: 1,
        ..Default::default()
    });
    draws.poses(&mut pool, &shapes, &frame);
    assert_eq!(pool.static_bytes, 72);
    pool.clear_pending();
    draws.poses(&mut pool, &shapes, &frame);
    assert_eq!(pool.static_bytes, 0);
    draws.forget_parts(&mut pool);
    draws.poses(&mut pool, &shapes, &frame);
    assert_eq!(pool.static_bytes, 72);
}
