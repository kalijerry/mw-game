//! 植物与火把掉什么、要不要支撑。下落行为在服务端与 `client/glue/tests/hosted/loose_sand.rs`。

mod kit;
use kit::cfg;
use mw_play::{PackConfig, VoxelGame};
use mw_world::{BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

#[test]
fn digging_plants_gives_items_and_the_torch_needs_a_floor() {
    let g = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg(),
        PackConfig::default(),
    )
    .unwrap();
    let reg = g.registry();
    let items = |name: &str| g.bindings().item_of(reg.lookup(name).expect(name));
    assert!(items("base:shrub").is_some(), "灌木掉浆果");
    assert!(items("base:grass_tuft").is_some(), "草丛掉植物纤维");
    assert!(items("base:torch_floor").is_some(), "火把掉火把");
    assert_eq!(
        items("base:torch_floor"),
        items("base:torch_north"),
        "贴墙和立地的火把掉同一个物品"
    );
    assert_eq!(items("base:torch_west"), items("base:torch_north"));
    assert!(
        reg.def(reg.lookup("base:torch_floor").unwrap())
            .unwrap()
            .needs_support
    );
    assert!(
        !reg.def(reg.lookup("base:stone").unwrap())
            .unwrap()
            .needs_support
    );
}
