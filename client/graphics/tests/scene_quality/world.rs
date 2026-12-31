//! 对照用的小场景：一池水，岸上立着几根方柱，能同时看见影子、倒影、云和墙角。
use mw_graphics::voxel::textures::TileSet;
use mw_scene::voxel::vertex::{flags, ChunkVertex};
use mw_scene::voxel::{ChunkMesh, MeshPart};

/// 法线编号对应的四个角，按 x、y、z 的低端和高端取；绕向和区块网格一致。
const FACES: [(u8, [[usize; 3]; 4]); 5] = [
    (0, [[1, 0, 0], [1, 1, 0], [1, 1, 1], [1, 0, 1]]),
    (1, [[0, 0, 1], [0, 1, 1], [0, 1, 0], [0, 0, 0]]),
    (2, [[0, 1, 0], [0, 1, 1], [1, 1, 1], [1, 1, 0]]),
    (4, [[1, 0, 1], [1, 1, 1], [0, 1, 1], [0, 0, 1]]),
    (5, [[0, 0, 0], [0, 1, 0], [1, 1, 0], [1, 0, 0]]),
];

/// 往网格里加一个长方体，底面看不见，不加。
fn boxed(part: &mut MeshPart, span: [[f32; 3]; 2], tile: u16) {
    for (normal, corners) in FACES {
        let first = part.vertices.len() as u32;
        part.vertices.extend(corners.map(|at| ChunkVertex {
            pos: [0, 1, 2].map(|axis| span[at[axis]][axis]),
            normal,
            u: 0,
            v: 0,
            tile,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: 0,
        }));
        part.indices
            .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
    }
}

/// 两种纯色方块。
pub fn tiles() -> TileSet {
    let mut set = TileSet::placeholder(2);
    for (layer, color) in set.layers.iter_mut().zip([[150, 140, 120], [50, 100, 200]]) {
        for px in layer.chunks_mut(4) {
            px[..3].copy_from_slice(&color);
        }
    }
    set
}

/// 三乘三个区块，中间一条是水。
pub fn chunks() -> Vec<ChunkMesh> {
    let keys = (0..3).flat_map(|x| (0..3).map(move |z| [x, 0, z]));
    keys.map(chunk).collect()
}

fn chunk(key: [i64; 3]) -> ChunkMesh {
    let mut opaque = MeshPart::default();
    let wet = key[2] == 1;
    let floor = if wet { 1. } else { 5. };
    boxed(&mut opaque, [[0.; 3], [16., floor, 16.]], 0);
    if !wet {
        boxed(&mut opaque, [[4., 5., 5.], [7., 13., 8.]], 0);
        boxed(&mut opaque, [[10., 5., 10.], [12., 8., 12.]], 0);
    }
    let mut translucent = MeshPart::default();
    if wet {
        let (normal, corners) = FACES[2];
        let liquid = |at: [usize; 3]| ChunkVertex {
            pos: [16. * at[0] as f32, 4.9, 16. * at[2] as f32],
            normal,
            u: 0,
            v: 0,
            tile: 1,
            block_light: 0,
            sky_light: 255,
            ao: 0,
            flags: flags::LIQUID | flags::FINE_UV,
        };
        translucent.vertices = corners.map(liquid).to_vec();
        translucent.indices = vec![0, 1, 2, 0, 2, 3];
    }
    ChunkMesh {
        key,
        revision: 1,
        opaque,
        translucent,
        lamps: Vec::new(),
    }
}
