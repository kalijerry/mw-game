//! 纯底座建造效率套件集成测试：朝向虚影预览、快捷栏 9 预设与有界校验、镜像权限与命令生成。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    base_items, HotbarPresets, MirrorAxis, Mode, PackConfig, RangePreview, Survival, VoxelGame,
    MAX_PRESET_FILE_BYTES, PRESET_COUNT,
};
use mw_player::{Camera, CellVec, Hit};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource};
use std::sync::Arc;

struct PendingSource;
impl ChunkSource for PendingSource {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("unused")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn test_game() -> VoxelGame {
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(PendingSource),
        glam::Vec3::ZERO,
        StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut chunk = Chunk::default();
    chunk.set(BlockPos::new(4, 3, 3).local(), stone);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), chunk);
    game
}

#[test]
fn ghost_preview_resolves_stairs_facing_and_slab_half() {
    let game = test_game();
    let stairs = game.registry().lookup("base:plank_stairs").unwrap();
    let slab = game.registry().lookup("base:plank_slab").unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let hit_top = Hit {
        cell: CellVec::new(4, 3, 3),
        normal: CellVec::Y,
        distance: 2.0,
    };
    let cam_east = Camera {
        eye: glam::DVec3::new(3.5, 5.0, 3.5),
        yaw: std::f32::consts::FRAC_PI_2,
        pitch: -0.2,
        fov_scale: 1.0,
    };
    let g_stairs = game
        .ghost_preview(Some(hit_top), &cam_east, Some(stairs))
        .expect("stairs must emit ghost preview");
    assert_eq!(g_stairs.cell, [4, 4, 3]);
    assert_eq!(g_stairs.facing, Some([1, 0, 0]));
    assert!(g_stairs.valid);
    assert!(g_stairs.boxes.len() >= 2);

    let hit_under = Hit {
        cell: CellVec::new(4, 3, 3),
        normal: CellVec::NEG_Y,
        distance: 2.0,
    };
    let g_slab = game
        .ghost_preview(Some(hit_under), &cam_east, Some(slab))
        .expect("slab must emit ghost preview");
    assert_eq!(g_slab.cell, [4, 2, 3]);
    assert_eq!(g_slab.facing, Some([0, 1, 0]));

    // 普通整格石块不弹出朝向虚影。
    assert_eq!(
        game.ghost_preview(Some(hit_top), &cam_east, Some(stone)),
        None
    );
}

#[test]
fn hotbar_presets_switch_two_creative_palettes_and_block_survival() {
    let mut game = test_game();
    let (items, _) = base_items().unwrap();
    let items = Arc::new(items);
    let stone = items.id("stone").unwrap();
    let dirt = items.id("dirt").unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut presets = HotbarPresets::empty();

    // 保存第 1 套配色（石头）与第 2 套配色（泥土）。
    inv.inv.set(0, Some(ItemStack::new(stone, 64)));
    {
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Creative,
        };
        presets.save_slot(0, &s).unwrap();
    }
    inv.inv.set(0, Some(ItemStack::new(dirt, 32)));
    {
        let s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Creative,
        };
        presets.save_slot(1, &s).unwrap();
    }
    let encoded = presets.encode().unwrap();
    let round_trip = HotbarPresets::decode(&encoded).unwrap();
    assert_eq!(round_trip, presets);

    // 生存模式禁止保存与切换预设。
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        assert!(round_trip.load_slot(0, &mut game, &mut s).is_err());
        assert_eq!(s.inv.inv.get(0).unwrap().item, dirt);
    }

    // 创造模式热键秒切回第 1 套。
    {
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Creative,
        };
        let count = round_trip.load_slot(0, &mut game, &mut s).unwrap();
        assert_eq!(count, 1);
        assert_eq!(s.inv.inv.get(0).unwrap().item, stone);
    }

    // 畸形与超限配置一律拒绝。
    let huge = " ".repeat(MAX_PRESET_FILE_BYTES + 1);
    assert!(HotbarPresets::decode(&huge).is_err());
    assert!(HotbarPresets::decode("mw-hotbar-presets-v2\n").is_err());
    assert!(HotbarPresets::decode("mw-hotbar-presets-v1\n99\t0\t1\tstone\n").is_err());
    assert!(HotbarPresets::decode("mw-hotbar-presets-v1\n0\t0\t0\tstone\n").is_err());
    assert!(round_trip.preset(PRESET_COUNT).is_none());
}

#[test]
fn mirror_and_range_preview_require_authorization_and_match_sculpt_command() {
    let mut game = test_game();
    game.set_sculpt_allowed(false);
    assert!(game.set_mirror_axis(Some(MirrorAxis::X(0))).is_err());
    assert!(game
        .set_range_preview(Some(RangePreview::Fill {
            pattern: "stone".into()
        }))
        .is_err());
    assert!(game.range_commit_command().is_err());

    game.set_sculpt_allowed(true);
    game.set_mirror_axis(Some(MirrorAxis::X(0))).unwrap();
    game.set_range_preview(Some(RangePreview::Fill {
        pattern: "stone".into(),
    }))
    .unwrap();
    let _ = game.remote_sculpt(mw_play::SculptRequest::Pos1(Some([2, 3, 4])));
    let _ = game.remote_sculpt(mw_play::SculptRequest::Pos2(Some([4, 5, 6])));
    let (_, src, mirrored) = game.mirror_preview_outline().unwrap();
    assert_eq!(src, ([2, 3, 4], [4, 5, 6]));
    assert_eq!(mirrored, ([-4, 3, 4], [-2, 5, 6]));
    assert_eq!(game.range_commit_command().unwrap(), "//mset stone x 0");
}
