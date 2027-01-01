//! `mw-landmark` 纯 CPU 边界、几何不变量、确定性与高 64 位坐标集成测试。
use glam::DVec3;
use mw_landmark::detail;
use mw_landmark::{Draw, Landmarks, Name, Relief};
use mw_scene::voxel::{ChunkMesh, SpaceId};
use mw_world::{BlockDef, BlockId, BlockPos, ChunkPos, Coord, Face, Registry, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::sync::Arc;

const ALL_FACES: [Face; 6] = [
    Face::PosX,
    Face::NegX,
    Face::PosY,
    Face::NegY,
    Face::PosZ,
    Face::NegZ,
];

fn assert_mesh_invariants(mesh: &ChunkMesh) {
    assert!(
        mesh.opaque.is_valid(),
        "opaque mesh invalid: {:?}",
        mesh.key
    );
    assert!(mesh.translucent.is_empty());
    assert_eq!(mesh.opaque.indices.len() % 3, 0);
    let count = mesh.opaque.vertices.len();
    for &idx in &mesh.opaque.indices {
        assert!(
            (idx as usize) < count,
            "index {idx} >= vertex count {count}"
        );
    }
    for v in &mesh.opaque.vertices {
        assert!(v.pos.iter().all(|c| c.is_finite()));
    }
}

fn registry_with_stone() -> Arc<Registry> {
    let mut registry = Registry::new();
    registry.register(BlockDef::solid("t:stone", 1)).unwrap();
    Arc::new(registry)
}

fn wait_draws(
    all: &mut Landmarks,
    eye: DVec3,
    sight: f32,
    expected: usize,
    drawn: impl Fn(ChunkPos) -> bool,
) -> Vec<Draw> {
    for _ in 0..2_000_000 {
        let draws = all.frame(eye, sight, &drawn);
        if draws.len() == expected {
            return draws;
        }
        std::thread::yield_now();
    }
    panic!("background landmark build did not finish in bounded yields");
}

#[test]
fn detail_levels_hysteresis_and_seen_boundaries() {
    assert_eq!(detail::STEPS, [1, 2, 4]);

    // 升档阈值：320 与 800（含精确边界）。
    assert_eq!(detail::level(-10.0, 0), 0);
    assert_eq!(detail::level(0.0, 0), 0);
    assert_eq!(detail::level(319.99, 0), 0);
    assert_eq!(detail::level(320.0, 0), 1);
    assert_eq!(detail::level(799.99, 0), 1);
    assert_eq!(detail::level(800.0, 0), 2);

    // 滞后降档阈值：320*0.9=288，800*0.9=720。
    assert_eq!(detail::level(288.0, 1), 1);
    assert_eq!(detail::level(287.99, 1), 0);
    assert_eq!(detail::level(720.0, 2), 2);
    assert_eq!(detail::level(719.99, 2), 1);
    assert_eq!(detail::level(287.99, 2), 0);

    // 超出最大档位的当前值会被钳制到有效档位。
    assert_eq!(detail::level(0.0, 5), 0);
    assert_eq!(detail::level(500.0, 5), 1);
    assert_eq!(detail::level(900.0, 5), 2);

    // 可见性边界：严格小于 sight 与 size*700。
    assert!(detail::seen(699.99, 1.0, 1000.0));
    assert!(!detail::seen(700.0, 1.0, 1000.0));
    assert!(detail::seen(999.99, 2.0, 1000.0));
    assert!(!detail::seen(1000.0, 2.0, 1000.0));
    assert!(!detail::seen(0.0, 0.0, 1000.0));
    assert!(!detail::seen(0.0, 10.0, 0.0));
}

#[test]
fn relief_single_and_adjacent_columns_cull_shared_walls() {
    let mut single = Relief::new([(BlockPos::new(2, 4, 3), 4, 5)]).unwrap();
    let frame = single.draw(SpaceId(1), |_| false);
    assert!(!frame.hidden);
    assert_eq!(frame.meshes.len(), 1);
    let mesh = &frame.meshes[0];
    assert_mesh_invariants(mesh);
    assert_eq!(mesh.opaque.vertices.len(), 24);
    assert_eq!(mesh.opaque.indices.len(), 36);
    let normals: BTreeSet<u8> = mesh.opaque.vertices.iter().map(|v| v.normal).collect();
    assert_eq!(normals.len(), 6);
    for face in ALL_FACES {
        assert!(normals.contains(&(face as u8)));
    }

    // 相邻等高两列共用一面内壁：12 - 2 = 10 面。
    let mut pair = Relief::new([
        (BlockPos::new(2, 4, 3), 4, 5),
        (BlockPos::new(3, 4, 3), 4, 5),
    ])
    .unwrap();
    let pair_frame = pair.draw(SpaceId(2), |_| false);
    assert_eq!(pair_frame.meshes.len(), 1);
    assert_mesh_invariants(&pair_frame.meshes[0]);
    assert_eq!(pair_frame.meshes[0].opaque.indices.len(), 10 * 6);
}

#[test]
fn relief_stepped_columns_override_inverted_filter_and_determinism() {
    let spans = [
        // 倒置区间应被过滤。
        (BlockPos::new(0, 10, 0), 9, 99),
        // 同列后写入覆盖先写入。
        (BlockPos::new(4, 10, 4), 12, 1),
        (BlockPos::new(4, 10, 4), 16, 3),
        // 相邻更矮一列：只扣掉 [12, 14] 重叠内壁。
        (BlockPos::new(5, 12, 4), 14, 4),
    ];
    let mut a = Relief::new(spans).unwrap();
    let mut b = Relief::new(spans).unwrap();
    let fa = a.draw(SpaceId(9), |_| false);
    let fb = b.draw(SpaceId(9), |_| false);

    assert_eq!(fa.place.at, fb.place.at);
    assert_eq!(fa.hidden, fb.hidden);
    assert_eq!(fa.removed, fb.removed);
    assert_eq!(fa.meshes, fb.meshes);

    let total_quads: usize = fa
        .meshes
        .iter()
        .map(|m| {
            assert_mesh_invariants(m);
            assert_eq!(m.opaque.indices.len() % 6, 0);
            m.opaque.indices.len() / 6
        })
        .sum();
    // 矮列[12,14]在区块0：顶1+底1+3外侧=5；
    // 高列跨区块0[10,15](底1+3外侧+朝矮列[10,11]1+[15,15]1=6)与区块1[16,16](顶1+3外侧+朝矮列1=5)，共11。
    assert_eq!(total_quads, 16);
    let tiles: BTreeSet<u16> = fa
        .meshes
        .iter()
        .flat_map(|m| m.opaque.vertices.iter().map(|v| v.tile))
        .collect();
    assert_eq!(tiles, BTreeSet::from([3, 4]));
}

#[test]
fn relief_high_coord_cross_chunk_handoff() {
    let cs = Coord::from(CHUNK_SIZE);
    let origins: [Coord; 2] = [-2_000_000_000_000, 2_000_000_000_000];
    for base_x in origins {
        let bx = (base_x / cs) * cs;
        let by = (1_000_000_000_000 / cs) * cs;
        let bz = (-1_000_000_000_000 / cs) * cs;
        let p0 = BlockPos::new(bx - 1, by - 1, bz - 1);
        let p1 = BlockPos::new(bx, by - 1, bz);
        let mut relief = Relief::new([(p0, by, 11), (p1, by, 11)]).unwrap();
        let first = relief.draw(SpaceId(42), |_| false);
        assert!(!first.hidden);
        assert_eq!(first.id, SpaceId(42));
        assert_eq!(first.place.at.x, (bx - cs) as f64);
        assert_eq!(first.place.at.y, (by - cs) as f64);
        assert_eq!(first.place.at.z, (bz - cs) as f64);
        for mesh in &first.meshes {
            assert_mesh_invariants(mesh);
            assert!(mesh.key.iter().all(|&k| (0..=1).contains(&k)));
        }
        // 无变化不重传。
        let idle = relief.draw(SpaceId(42), |_| false);
        assert!(idle.meshes.is_empty() && idle.removed.is_empty() && !idle.hidden);
        // 单段交接给真区块。
        let partial = relief.draw(SpaceId(42), |c| c == p0.chunk());
        assert_eq!(partial.removed, [[0, 0, 0]]);
        assert!(!partial.hidden);
        // 全部交接后隐藏，恢复后完整重发。
        assert!(relief.draw(SpaceId(42), |_| true).hidden);
        let restored = relief.draw(SpaceId(42), |_| false);
        assert!(!restored.hidden);
        assert_eq!(restored.meshes, first.meshes);
    }
}

#[test]
fn landmarks_empty_duplicate_and_withdraw_lifecycle() {
    let reg = registry_with_stone();
    let mut all = Landmarks::new(reg, Arc::new(|t| t as u16), 500);
    let eye = DVec3::new(0.0, 0.0, 0.0);

    assert_eq!(all.reach(eye, 2000.0), 0.0);
    assert!(all.frame(eye, 2000.0, |_| false).is_empty());
    assert!(all.withdraw().is_empty());
    assert!(all.take_gone().is_empty());

    let empty_name: Name = ("empty", BlockPos::new(100, 0, 100));
    let solid_a: Name = ("pillar_a", BlockPos::new(500, 0, 0));
    let solid_b: Name = ("pillar_b", BlockPos::new(500, 0, 64));
    let wanted = [empty_name, solid_a, solid_b];

    all.follow(&wanted, |&(tag, at)| {
        move |_: &Registry| {
            if tag == "empty" {
                return Vec::new();
            }
            (0..4 * 8 * 4)
                .map(|i| (at.offset([i % 4, (i / 4) % 8, i / 32]), BlockId(1)))
                .collect()
        }
    });

    // 空建筑最终不会产生 Draw，只有两座实体建筑返回。
    let first = wait_draws(&mut all, eye, 2000.0, 2, |_| false);
    let ids: Vec<SpaceId> = first.iter().map(|d| d.id).collect();
    assert_eq!(ids, vec![SpaceId(501), SpaceId(502)]);
    for d in &first {
        assert!(!d.hidden);
        for m in &d.meshes {
            assert_mesh_invariants(m);
        }
    }

    // 同名同原点再次 follow 不重建、不产生 gone。
    all.follow(&wanted, |_| |_| panic!("must not rebuild existing site"));
    assert!(all.take_gone().is_empty());

    // 移除一座：只归还其编号。
    all.follow(&[solid_b], |_| |_| panic!("must not rebuild kept site"));
    assert_eq!(all.take_gone(), vec![SpaceId(500), SpaceId(501)]);
    assert!(all.take_gone().is_empty());

    // 撤销全部并重发。
    assert_eq!(all.withdraw(), vec![SpaceId(502)]);
    let resent = all.frame(eye, 2000.0, |_| false);
    assert_eq!(resent.len(), 1);
    assert_eq!(resent[0].id, SpaceId(502));
    assert!(!resent[0].meshes.is_empty());
}

#[test]
fn landmarks_high_coord_site_and_level_switch() {
    let reg = registry_with_stone();
    let origin = BlockPos::new(2_000_000_000_000, 64, -2_000_000_000_000);
    let name: Name = ("beacon", origin);
    let mut all = Landmarks::new(reg, Arc::new(|t| t as u16), 900);
    all.follow(&[name], move |&(_, at)| {
        move |_: &Registry| {
            let mut cells = Vec::new();
            for x in 0..8 {
                for y in 0..16 {
                    for z in 0..8 {
                        cells.push((at.offset([x, y, z]), BlockId(1)));
                    }
                }
            }
            cells
        }
    });

    let base = DVec3::new(origin.x as f64, origin.y as f64, origin.z as f64);
    let far_eye = base + DVec3::new(-900.0, 8.0, 4.0);
    let far = wait_draws(&mut all, far_eye, 2500.0, 1, |_| false);
    assert_eq!(far[0].id, SpaceId(900));
    assert!(!far[0].hidden);
    assert!(!far[0].meshes.is_empty());
    assert!(far[0].meshes.iter().all(|m| m.revision == 4));
    for m in &far[0].meshes {
        assert_mesh_invariants(m);
    }
    let reach = all.reach(far_eye, 2500.0);
    assert!(reach.is_finite() && reach > 900.0);

    // 走近到 400 格，切换到更细一档（step = 2）。
    let mid_eye = base + DVec3::new(-400.0, 8.0, 4.0);
    let mid = all.frame(mid_eye, 2500.0, |_| false);
    assert_eq!(mid.len(), 1);
    assert!(!mid[0].hidden);
    assert!(!mid[0].meshes.is_empty());
    assert!(mid[0].meshes.iter().all(|m| m.revision == 2));
    for m in &mid[0].meshes {
        assert_mesh_invariants(m);
    }
}
