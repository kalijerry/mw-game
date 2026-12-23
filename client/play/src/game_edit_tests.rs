//! 单机直接写回退路径：同格同方块不扣料、不返回已放置。

use crate::survival::{Hand, Mode, Survival};
use crate::{default_items, PackConfig, VoxelGame};
use glam::Vec3;
use mw_items::{ItemStack, PlayerInv};
use mw_player::CellVec;
use mw_player::UseAction;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct Empty;
impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

#[test]
fn direct_place_fallback_does_not_consume_when_cell_already_has_same_block() {
    // 只借它登记好的方块表和本机方块世界，不推进模拟。
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        Vec3::ZERO,
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stone_item = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(stone_item, 3)));
    let stone = game.registry().lookup("base:stone").unwrap();
    let at = BlockPos::new(0, 80, 2);
    game.dim
        .streamer
        .world_mut()
        .insert_chunk(at.chunk(), Chunk::default());
    game.set_block(at, stone).unwrap();
    let camera = game.player().camera();
    let mut requests = Vec::new();
    let mut survival = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let placed = game.place_block(
        Some(UseAction::Place(CellVec::new(at.x, at.y, at.z))),
        None,
        &camera,
        Some(stone),
        Hand::Main,
        Some(&mut survival),
        &mut requests,
    );
    assert!(placed.is_none());
    assert!(requests.is_empty());
    assert_eq!(inv.inv.get(0).map(|s| s.count), Some(3));
}
