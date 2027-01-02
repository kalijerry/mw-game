//! 验证直通/并行打包逐位一致、近景优先预算调度、防饿死与队列原子性。
use super::{
    budget::UploadBudget,
    pack::{pack_chunk, pack_part, pack_vertex, Packer},
    pool::words,
    world::World,
};
use glam::DVec3;
use mw_scene::{
    delivery::{Catalog, Changes, SpaceDraws, SpaceFrame},
    voxel::{ChunkMesh, ChunkVertex, MeshPart, Placement, SpaceId},
};

const FAR_ORIGIN: [i64; 3] = [1 << 34, 1, -(1 << 34)];

fn vertex(s: u32) -> ChunkVertex {
    ChunkVertex {
        pos: [
            (s % 17) as f32 * 0.25 - 2.0,
            ((s / 3) % 19) as f32 * 0.125,
            ((s / 7) % 13) as f32 - 6.0,
        ],
        normal: (s % 256) as u8,
        u: ((s * 3) % 256) as u8,
        v: ((s * 5) % 256) as u8,
        tile: (s * 37 % 4096) as u16,
        block_light: ((s * 11) % 256) as u8,
        sky_light: ((s * 13) % 256) as u8,
        ao: (s % 4) as u8,
        flags: ((s / 5) % 64) as u8,
    }
}

fn quad_part(quads: usize, seed: u32) -> MeshPart {
    let mut vertices = Vec::with_capacity(quads * 4);
    let mut indices = Vec::with_capacity(quads * 6);
    for q in 0..quads as u32 {
        let base = q * 4;
        for c in 0..4 {
            vertices.push(vertex(seed.wrapping_add(q * 7 + c)));
        }
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    MeshPart { vertices, indices }
}

pub(super) fn make_mesh(key: [i64; 3], revision: u64, quads: usize, seed: u32) -> ChunkMesh {
    ChunkMesh {
        key,
        revision,
        opaque: quad_part(quads, seed),
        translucent: quad_part(quads / 4, seed.wrapping_add(999)),
        ..Default::default()
    }
}

pub(super) fn ref_pack(part: &MeshPart) -> Vec<u32> {
    let mut out = Vec::with_capacity(part.vertices.len() * 5);
    for v in &part.vertices {
        out.extend(words(&v.to_bytes()));
    }
    out
}

#[test]
fn direct_pack_matches_reference_bytes() {
    let part = quad_part(256, 17);
    for v in &part.vertices {
        let expected: Vec<u32> = words(&v.to_bytes()).collect();
        assert_eq!(pack_vertex(v).as_slice(), expected.as_slice());
    }
    assert_eq!(pack_part(&part), ref_pack(&part));
    assert!(pack_part(&MeshPart::default()).is_empty());
}

#[test]
fn parallel_packer_matches_serial_bit_for_bit() {
    let meshes: Vec<_> = (0..64)
        .map(|i| make_mesh([i, 0, 0], 1, 256, i as u32 * 31))
        .collect();
    let (serial, mut parallel) = (Packer::new(1), Packer::new(4));
    assert_eq!((serial.threads(), parallel.threads()), (1, 4));
    let borrowed: Vec<_> = meshes
        .iter()
        .enumerate()
        .map(|(i, m)| (m, i % 3 != 0))
        .collect();
    for ((s, p), (_, need_idx)) in serial
        .pack_borrowed(&borrowed)
        .iter()
        .zip(parallel.pack_borrowed(&borrowed))
        .zip(&borrowed)
    {
        assert_eq!(s.vertices, p.vertices);
        assert_eq!(s.indices, p.indices);
        assert_eq!(p.indices[0].is_some(), *need_idx);
    }
    let owned: Vec<_> = meshes
        .iter()
        .cloned()
        .enumerate()
        .map(|(i, m)| (m, i % 2 == 0))
        .collect();
    for (i, (_, packed)) in parallel.pack_owned(owned).iter().enumerate() {
        let expect = pack_chunk(&meshes[i], i % 2 == 0);
        assert_eq!(packed.vertices, expect.vertices);
        assert_eq!(packed.indices, expect.indices);
    }
    let big = make_mesh(FAR_ORIGIN, 1, 17_000, 77);
    let (sb, pb) = (
        serial.pack_borrowed(&[(&big, true)]),
        parallel.pack_borrowed(&[(&big, true)]),
    );
    assert_eq!(sb[0].vertices, pb[0].vertices);
    assert_eq!(sb[0].indices, pb[0].indices);
    let ob = parallel.pack_owned(vec![(big.clone(), false)]);
    assert_eq!(ob[0].1.vertices, pack_chunk(&big, false).vertices);
    assert!(ob[0].1.indices[0].is_none());
}

#[test]
fn upload_budget_is_near_first_and_never_drops_chunks() {
    let budget = UploadBudget {
        max_chunks: 4,
        max_bytes: 256 * 1024,
        oldest_every: 4,
    };
    let (mut world, mut catalog) = (
        World::with_config(Packer::new(2), budget),
        Catalog::default(),
    );
    let eye = DVec3::from(FAR_ORIGIN.map(|c| c as f64 * 16.0 + 8.0));
    let meshes = (0..64i64)
        .rev()
        .map(|dz| {
            make_mesh(
                [FAR_ORIGIN[0], FAR_ORIGIN[1], FAR_ORIGIN[2] + dz],
                1,
                64,
                dz as u32,
            )
        })
        .collect();
    let batch = catalog.publish(
        1,
        Changes {
            meshes,
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &batch));
    assert_eq!((world.resident(), world.pending_uploads()), (4, 60));
    for dz in 0..4i64 {
        let key = (None, [FAR_ORIGIN[0], FAR_ORIGIN[1], FAR_ORIGIN[2] + dz]);
        assert!(world.meshes.contains_key(&key), "缺少近景区块 dz={dz}");
    }
    let mut drains = 1;
    while world.has_pending_uploads() {
        assert!((1..=4).contains(&world.drain_uploads(eye, false)));
        drains += 1;
        assert!(drains < 40, "队列未能在有限步内排空");
    }
    assert_eq!(world.resident(), 64);
    let huge = make_mesh(
        [FAR_ORIGIN[0], FAR_ORIGIN[1], FAR_ORIGIN[2] - 1],
        1,
        4000,
        5,
    );
    let hb = catalog.publish(
        1,
        Changes {
            meshes: vec![huge],
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &hb));
    assert_eq!(world.resident(), 65);
    assert!(!world.has_pending_uploads());
}

#[test]
fn queued_updates_coalesce_cancel_and_validate_atomically() {
    let budget = UploadBudget {
        max_chunks: 1,
        max_bytes: 1024 * 1024,
        oldest_every: 4,
    };
    let (mut world, mut catalog) = (
        World::with_config(Packer::new(1), budget),
        Catalog::default(),
    );
    let (eye, k0, k1, k2) = (DVec3::ZERO, [0, 0, 0], [10, 0, 0], [20, 0, 0]);
    let (space, sk) = (SpaceId(7), [3, 0, 0]);
    let b1 = catalog.publish(
        1,
        Changes {
            meshes: vec![
                make_mesh(k0, 1, 16, 1),
                make_mesh(k1, 1, 16, 2),
                make_mesh(k2, 1, 16, 3),
            ],
            spaces: SpaceDraws {
                gone: vec![],
                frames: vec![SpaceFrame {
                    id: space,
                    place: Placement::REST,
                    cut: false,
                    hidden: false,
                    bend: None,
                    meshes: vec![make_mesh(sk, 1, 8, 4)],
                    removed: vec![],
                }],
            },
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &b1));
    assert_eq!(world.pending_uploads(), 3);
    let mut b2 = catalog.publish(
        1,
        Changes {
            meshes: vec![make_mesh(k1, 2, 16, 22)],
            removed: vec![k2],
            spaces: SpaceDraws {
                gone: vec![space],
                frames: vec![],
            },
            ..Default::default()
        },
        Clone::clone,
    );
    // 模拟仅光照更新覆盖仍在队列中的几何重建，须保留 geometry=true 不漏索引。
    b2.versions[0].geometry = false;
    let mut stale = b2.clone();
    stale.versions[0].revision = 1;
    stale.changes.meshes[0].revision = 1;
    assert!(!world.apply_at(eye, &stale));
    let mut bad = b2.clone();
    bad.changes.meshes[0].opaque.indices[0] = 9999;
    assert!(!world.apply_at(eye, &bad));
    assert_eq!(world.stamp, b1.stamp);
    assert!(world.apply_at(eye, &b2));
    assert!(!world.has_pending_uploads());
    assert_eq!(world.resident(), 2);
    let k1_res = &world.meshes[&(None, k1)];
    assert_eq!(k1_res.version.revision, 2);
    assert!(k1_res.version.geometry && k1_res.parts[0].index.len > 0);
    assert!(!world.meshes.contains_key(&(None, k2)));
    assert!(!world.meshes.contains_key(&(Some(space), sk)));
    let b3 = catalog.publish(
        1,
        Changes {
            meshes: vec![
                make_mesh([30, 0, 0], 1, 8, 30),
                make_mesh([31, 0, 0], 1, 8, 31),
            ],
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &b3));
    assert_eq!(world.drain_uploads(eye, true), 1);
    assert!(!world.has_pending_uploads());
    let b4 = catalog.publish(
        1,
        Changes {
            meshes: vec![
                make_mesh([40, 0, 0], 1, 8, 40),
                make_mesh([41, 0, 0], 1, 8, 41),
            ],
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &b4));
    assert_eq!(world.pending_uploads(), 1);
    let new_world = catalog.publish(
        2,
        Changes {
            meshes: vec![make_mesh([50, 0, 0], 1, 8, 50)],
            ..Default::default()
        },
        Clone::clone,
    );
    assert!(world.apply_at(eye, &new_world));
    assert!(!world.has_pending_uploads());
    assert_eq!(world.resident(), 1);
    assert!(world.meshes.contains_key(&(None, [50, 0, 0])));
}
