//! 联机熔炉：服务端 `furnaces` v2 内容与燃烧状态装进本机熔炉，窗口读这一份。

use mw_items::ItemStack;
use mw_mod_containers::{Burn, Chest, Containers, FURNACE_SLOTS};
use mw_play::{PackConfig, VoxelGame};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

/// 区块全由测试装入。
struct Empty;

impl ChunkSource for Empty {
    fn generate(&self, _: ChunkPos) -> Chunk {
        Chunk::default()
    }
}

fn stack(game: &VoxelGame, key: &str, n: u32) -> ItemStack {
    ItemStack::new(game.chests().items().id(key).unwrap(), n)
}

fn encode(game: &VoxelGame, at: BlockPos, fill: &[(usize, &str, u32)], burn: Burn) -> Vec<u8> {
    let items = game.chests().items().clone();
    let mut slots = vec![None; FURNACE_SLOTS];
    for &(i, key, n) in fill {
        slots[i] = Some(stack(game, key, n));
    }
    let mut all = Containers::new(items.clone());
    all.insert([at.x, at.y, at.z], Chest::furnace(slots, burn, items));
    all.encode_furnaces().unwrap()
}

#[test]
fn server_furnace_replaces_the_local_one_including_the_burn_and_bad_input_leaves_it_alone() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap();
    let at = BlockPos::new(1, 2, 3);
    let mut chunk = Chunk::default();
    chunk.set(at.local(), game.registry().lookup("base:furnace").unwrap());
    game.apply_remote_chunk(at.chunk(), chunk);
    // 先开出本机的窗口副本，再放一点本机预测的内容。
    let empty = encode(&game, at, &[], Burn::default());
    game.install_remote_furnace(at, &empty).unwrap();
    let local = game.furnace_at(at).unwrap();
    let dirt = stack(&game, "dirt", 2);
    local.write().unwrap().set_slot(1, Some(dirt), 64);

    let burn = Burn {
        fuel_left_ms: 20_000,
        fuel_max_ms: 32_000,
        progress_ms: 1_000,
        duration_ms: 4_000,
        recipe: Some("smelt_iron".into()),
    };
    let bytes = encode(
        &game,
        at,
        &[(0, "iron_ore", 2), (3, "iron_ingot", 1)],
        burn.clone(),
    );
    game.install_remote_furnace(at, &bytes).unwrap();
    {
        let f = local.read().unwrap();
        assert_eq!(f.slot(0), Some(stack(&game, "iron_ore", 2)));
        assert_eq!(f.slot(1), None, "本机的预测内容被服务端内容整个换掉");
        assert_eq!(f.slot(3), Some(stack(&game, "iron_ingot", 1)));
        assert_eq!(
            (f.fuel_left_ms, f.fuel_max_ms, f.progress_ms, f.duration_ms),
            (20_000, 32_000, 1_000, 4_000)
        );
        assert_eq!(f.active_recipe.as_deref(), Some("smelt_iron"));
    }

    // 该处不是熔炉、编码损坏：都报错，本机熔炉不动。
    let other = at.offset([1, 0, 0]);
    assert!(game.install_remote_furnace(other, &bytes).is_err());
    assert!(game
        .install_remote_furnace(at, &bytes[..bytes.len() - 1])
        .is_err());
    // 箱子的编码不能当熔炉装。
    let chest_bytes = {
        let items = game.chests().items().clone();
        let mut all = Containers::new(items.clone());
        all.insert([at.x, at.y, at.z], Chest::new(27, items));
        all.encode().unwrap()
    };
    assert!(game.install_remote_furnace(at, &chest_bytes).is_err());
    assert_eq!(
        local.read().unwrap().slot(0),
        Some(stack(&game, "iron_ore", 2))
    );
}
