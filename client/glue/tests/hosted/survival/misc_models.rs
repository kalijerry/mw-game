//! 资源包里的模型装配到画面这边的方块表上。只装配，不开宿主。
use mw_play::{PackConfig, VoxelGame};
use mw_scene::voxel::{models::Models, parts_spec::Templates};
use mw_stream::StreamConfig;
use mw_world::{
    connection_mask, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Face, Shape, World,
};
use std::sync::Arc;

const PACK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn blocks() -> String {
    mw_pack_index::blocks_json(std::path::Path::new(PACK)).unwrap()
}

fn read(file: &str) -> String {
    std::fs::read_to_string(format!("{PACK}{file}")).unwrap()
}

fn pack_models() -> Models {
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = blocks();
    let mut models = Models::from_pack(&templates, &blocks, &mw_play::conduit_group).unwrap();
    // 透不透明决定栅栏和玻璃板连不连，和正式客户端一样登记。
    models.add_finishes(&blocks).unwrap();
    models
}

fn game(models: &Models) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let packs = PackConfig::default();
    VoxelGame::open_remote(models, Arc::new(Empty), glam::Vec3::ZERO, cfg, packs).unwrap()
}

#[test]
fn machine_and_cable_blocks_take_their_pack_shapes_and_textures() {
    let game = game(&pack_models());
    let reg = game.registry();
    for name in ["base:press", "base:cable_t3"] {
        let def = reg.def(reg.lookup(name).unwrap()).unwrap();
        assert!(matches!(def.shape, Shape::Parts(_)), "{name}");
    }
    // Every model texture has a resident slot, and none is the missing tile.
    let names = game.tile_names();
    assert!(!names.is_empty());
    assert!(names.iter().all(|(slot, _)| *slot != 0));
}

#[test]
fn without_models_blocks_stay_full_cubes() {
    let game = game(&Models::default());
    let reg = game.registry();
    let def = reg.def(reg.lookup("base:press").unwrap()).unwrap();
    assert!(matches!(def.shape, Shape::Full));
}

/// 栅栏朝东边的方块伸不伸横杆。
fn fence_reaches(name: &str, neighbor: &str) -> bool {
    let game = game(&pack_models());
    let reg = game.registry();
    let mut world = World::new();
    let pos = BlockPos::new(4, 4, 4);
    world.insert_chunk(pos.chunk(), Chunk::default());
    world.set_block(pos, reg.lookup(name).unwrap());
    world.set_block(pos.neighbor(Face::PosX), reg.lookup(neighbor).unwrap());
    let east = Face::ALL.iter().position(|f| *f == Face::PosX).unwrap();
    connection_mask(&world, reg, pos) == 1 << east
}

#[test]
fn fences_join_fences_gates_and_walls_but_not_loose_shapes() {
    for joined in [
        "base:fence_wood",
        "base:fence_steel",
        "base:fence_gate_wood",
        "base:stone",
    ] {
        assert!(fence_reaches("base:fence_wood", joined), "{joined}");
    }
    for apart in ["base:torch_floor", "base:cable_t3", "base:press"] {
        assert!(!fence_reaches("base:fence_wood", apart), "{apart}");
    }
}

#[test]
fn fence_rails_block_the_gap_between_posts() {
    let game = game(&pack_models());
    let reg = game.registry();
    let boxes = reg.collision_boxes(reg.lookup("base:fence_wood").unwrap());
    for edge in [0, 2] {
        assert!(boxes.iter().any(|b| b.min[edge] == 0));
        assert!(boxes.iter().any(|b| b.max[edge] == mw_world::UNITS));
    }
    // 没有朝上下伸的臂。
    let Shape::Parts(shape) = &reg
        .def(reg.lookup("base:fence_wood").unwrap())
        .unwrap()
        .shape
    else {
        panic!("栅栏没有模型");
    };
    let arms = shape.arms().unwrap();
    assert_eq!(arms.boxes.iter().filter(|b| !b.is_empty()).count(), 4);
}

#[test]
fn flowers_with_petals_sway_as_a_whole() {
    let mut models = pack_models();
    models.add_finishes(&blocks()).unwrap();
    let game = game(&models);
    let reg = game.registry();
    for name in ["base:flower_red", "base:flower_red"] {
        let def = reg.def(reg.lookup(name).unwrap()).unwrap();
        assert!(def.finish.petals.is_some() && def.waving, "{name}");
    }
}
