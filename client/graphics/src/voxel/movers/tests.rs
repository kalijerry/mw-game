use super::super::layers::dedupe;
use super::super::textures::TileSet;
use super::*;
use mw_scene::voxel::vertex::ChunkVertex;
use mw_scene::voxel::MeshPart;

/// 朝 +Y 的小方片，左下角在 (`x`, `y`, `z`)。
fn tile_at(x: f32, y: f32, z: f32) -> Vec<ChunkVertex> {
    [(0., 0.), (0., 1.), (1., 1.), (1., 0.)]
        .map(|(dx, dz)| ChunkVertex {
            pos: [x + dx, y, z + dz],
            normal: 2,
            u: dx as u8,
            v: dz as u8,
            tile: 3,
            block_light: 40,
            sky_light: 200,
            ao: 1,
            flags: 8,
        })
        .to_vec()
}

fn mesh(key: [i64; 3], at: &[[f32; 3]]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    for &[x, y, z] in at {
        let b = opaque.vertices.len() as u32;
        opaque.vertices.extend(tile_at(x, y, z));
        opaque.indices.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    }
    ChunkMesh {
        key,
        revision: 1,
        opaque,
        ..Default::default()
    }
}

fn quads(count: usize) -> Vec<Quad> {
    let at: Vec<_> = (0..count)
        .map(|i| [(i * 7 % 31) as f32, (i % 5) as f32, (i * 3 % 17) as f32])
        .collect();
    quad::of_mesh(&mesh([0; 3], &at), &LayerTable::default()).collect()
}

#[test]
fn a_quad_keeps_its_place_tile_and_light() {
    let mesh = mesh([1, 0, -1], &[[2., 3., 4.]]);
    // 前两个槽位的图相同，3 号槽位换成第 2 层。
    let set = TileSet {
        size: 1,
        layers: [0, 0, 5, 9].map(|c| vec![c; 4]).to_vec(),
        surfaces: vec![],
    };
    let table = dedupe(&set, 16).table;
    let found: Vec<_> = quad::of_mesh(&mesh, &table).collect();
    assert_eq!(found.len(), 1);
    let q = found[0];
    assert_eq!(q.at, Vec3::new(18., 3., -12.));
    assert_eq!(q.sides, [Vec3::Z, Vec3::X]);
    let [a, b, c] = q.packed().map(|r| r[3].to_le_bytes());
    assert_eq!(a, [2, 0, 8, 1], "贴图、标志、遮蔽");
    assert_eq!(b, [0, 0, 0, 1], "两个角的贴图坐标");
    assert_eq!(c, [1, 0, 40, 200], "第三个角、方块光、天光");
}

#[test]
fn flat_slivers_and_loose_triangles_are_left_out() {
    let mut thin = mesh([0; 3], &[[0.; 3]]);
    thin.opaque.vertices.iter_mut().for_each(|v| v.pos[0] = 0.);
    assert_eq!(quad::of_mesh(&thin, &LayerTable::default()).count(), 0);
    let mut loose = mesh([0; 3], &[[0.; 3]]);
    loose.opaque.indices = vec![0, 1, 2, 1, 2, 3];
    assert_eq!(quad::of_mesh(&loose, &LayerTable::default()).count(), 0);
}

/// 树里每个面恰好在一片叶子里，每个盒子都包得住它下面的面，跳转只往后。
#[test]
fn the_tree_holds_every_quad_once_and_never_jumps_back() {
    for count in [1, 4, 5, 9, 333, MOST] {
        let all = quads(count);
        let words = tree::pack(&all);
        assert!(words.len() <= tree::MOST_WORDS, "{count} 个面放不下");
        let [nodes, start, ..] = words[0];
        let mut seen = vec![0; count];
        for i in 0..nodes {
            let [lo, hi] = [0, 1].map(|k| words[(1 + 2 * i + k) as usize]);
            let skip = lo[3] & 0xffff;
            assert!(skip > i && skip <= nodes);
            let (first, held) = (hi[3] & 0xfff, (hi[3] >> 12) & 15);
            // 这棵树的面都朝 +Y，未用的叶子槽始终能跳过。
            let back = (lo[3] >> 16) | (hi[3] & 0xffff_0000);
            for octant in 0..8 {
                let expected = if octant & 2 != 0 {
                    15
                } else if held == 0 {
                    0
                } else {
                    15 & (15 << held)
                };
                assert_eq!((back >> (4 * octant)) & 15, expected);
            }
            let corner = |w: [u32; 4]| Vec3::from([w[0], w[1], w[2]].map(f32::from_bits));
            for q in first..first + held {
                seen[q as usize] += 1;
                // 树按自己的次序排面，照贴图、位置认回原来那个。
                let at = (start + 3 * q) as usize;
                let same = |q: &Quad| q.packed() == words[at..at + 3];
                let was = all.iter().position(same).expect("树里多出一个面");
                let [a, b] = all[was].bounds();
                assert!(corner(lo).cmple(a).all() && corner(hi).cmpge(b).all());
            }
        }
        assert!(seen.iter().all(|&n| n == 1));
        let mut kept: Vec<_> = words[start as usize..].to_vec();
        let mut given: Vec<_> = all.iter().flat_map(Quad::packed).collect();
        kept.sort_unstable();
        given.sort_unstable();
        assert!(kept == given, "{count} 个面有的丢了，有的重了");
    }
}

fn found(all: &[Quad], eye: Vec3) -> Vec<Found<'_>> {
    let one = |quad| Found {
        away: Quad::away(quad, eye),
        quad,
        to: None,
    };
    all.iter().map(one).collect()
}

#[test]
fn a_crowd_keeps_the_nearest() {
    let all = quads(40);
    let eye = Vec3::new(3., 0., 3.);
    let mut far: Vec<_> = all.iter().map(|q| q.away(eye)).collect();
    far.sort_by(f32::total_cmp);
    let kept = nearest(found(&all, eye), 10);
    assert_eq!(kept.len(), 10);
    assert!(kept.iter().all(|q| q.away(eye) <= far[9]));
}

#[test]
fn a_leaf_keeps_the_winding_of_overlapping_and_rotated_faces() {
    let [plain] = quads(1).try_into().expect("一个面");
    let mut reverse = plain;
    reverse.sides.swap(0, 1);
    let rotated = plain.moved(&Mat4::from_rotation_z(std::f32::consts::FRAC_PI_4));
    // 两个非零积相消时不能用来断定法线分量的符号。
    let mut uncertain = plain;
    uncertain.sides = [Vec3::new(1., 1., 0.), Vec3::new(1., 1., 1.)];
    let faces = [plain, reverse, rotated, uncertain];
    assert_eq!(faces.map(|q| q.back_octants()), [0xcc, 0x33, 0x44, 0]);

    let words = tree::pack(&faces);
    let back = (words[1][3] >> 16) | (words[2][3] & 0xffff_0000);
    assert_eq!(back, 0x1522_1522);

    // 两个相反的面进入同一棵更大的树时，根节点不能整枝跳过。
    let words = tree::pack(&[plain, plain, reverse, reverse, rotated]);
    assert_eq!(words[1][3] >> 16, 0);
    assert_eq!(words[2][3] >> 16, 0);
}
