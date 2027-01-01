//! 可复现的区块场景，使用生产网格而非手写三角形。
use mw_scene::voxel::{world_mesh::chunk_mesh, ChunkMesh, CHUNK};
use mw_world::{
    BlockDef, BlockPos, Chunk, ChunkMesher, ChunkPos, Coord, GreedyMesher, Registry, World, AIR,
};

use crate::reference::Ray;

pub type Key = [Coord; 3];
pub const ANCHOR: Key = [-(1 << 30), 0, 0];
const EDGE: Coord = CHUNK as Coord;
const NEAR_TARGET: [Coord; 3] = [-11, 5, 3];
const FAR_TARGET: [Coord; 3] = [82, 5, 3];

pub struct Scene {
    world: World,
    registry: Registry,
    pub chunks: Vec<ChunkMesh>,
}

impl Scene {
    pub fn new() -> Self {
        let mut world = World::new();
        let mut registry = Registry::new();
        let stone = registry.register(BlockDef::solid("base:stone", 0)).unwrap();
        for chunk_x in -1..=6 {
            world.insert_chunk(chunk_pos(chunk_x), Chunk::filled(AIR));
        }
        for x in -EDGE..7 * EDGE {
            for z in 0..EDGE {
                for y in 0..height(x, z) {
                    world.set_block(block_pos([x, y, z]), stone);
                }
            }
        }
        for at in [NEAR_TARGET, FAR_TARGET] {
            world.set_block(block_pos(at), stone);
        }
        let chunks = (-1..=6)
            .map(|x| build_mesh(&world, &registry, x, 1))
            .collect();
        Self {
            world,
            registry,
            chunks,
        }
    }

    pub fn remove_near_target(&mut self) {
        self.world.set_block(block_pos(NEAR_TARGET), AIR);
        self.chunks[0] = build_mesh(&self.world, &self.registry, -1, 2);
    }

    pub fn unload_far_chunk(&mut self) {
        self.world.remove_chunk(chunk_pos(5));
        // 原区块 5 的两侧都重新生成暴露的边界面。
        self.chunks[5] = build_mesh(&self.world, &self.registry, 4, 2);
        self.chunks[7] = build_mesh(&self.world, &self.registry, 6, 2);
        self.chunks.remove(6);
    }
}

fn chunk_pos(x: Coord) -> ChunkPos {
    ChunkPos::new(ANCHOR[0] + x, ANCHOR[1], ANCHOR[2])
}

fn block_pos([x, y, z]: [Coord; 3]) -> BlockPos {
    BlockPos::new(
        ANCHOR[0] * EDGE + x,
        ANCHOR[1] * EDGE + y,
        ANCHOR[2] * EDGE + z,
    )
}

fn build_mesh(world: &World, registry: &Registry, x: Coord, revision: u64) -> ChunkMesh {
    let at = chunk_pos(x);
    chunk_mesh(&GreedyMesher.mesh(world, registry, at), at, revision)
}

fn height(x: Coord, z: Coord) -> Coord {
    // 小片台地，让区块网格同时有合并的水平面和起伏边缘。
    1 + (x.div_euclid(3) + z.div_euclid(5)).rem_euclid(3)
}

pub fn relative_origin(key: Key) -> [f64; 3] {
    std::array::from_fn(|axis| ((key[axis] - ANCHOR[axis]) * EDGE) as f64)
}

pub fn rays() -> Vec<Ray> {
    let mut rays = vec![
        Ray::new([-512., 5.25, 3.375], [1., 0., 0.], 0., 640.), // -11 或 82
        Ray::new([-512., 5.25, 3.375], [1., 0., 0.], 0., 550.), // 距离上限
        Ray::new([-512., 5.25, 3.375], [1., 0., 0.], 550., 640.), // 跳过近处
        Ray::new([-512., 6.25, 3.375], [1., 0., 0.], 0., 640.), // 场景内无几何
        Ray::new([95.5, 0.375, 2.25], [1., 0., 0.], 0., 4.),    // 卸载后暴露的区块边界
    ];
    for x in -16..112 {
        for z in [1.375, 4.375, 9.375, 14.375] {
            rays.push(Ray::new([x as f32 + 0.25, 20., z], [0., -1., 0.], 0., 32.));
        }
    }
    rays
}
