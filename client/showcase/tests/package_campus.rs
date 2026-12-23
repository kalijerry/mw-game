//! 封装厂区整厂运行核对：塑封测试车间的成品柜收到二代芯片，先进封装车间的成品柜同时收到三、四代芯片。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_showcase::{campus, ctx};
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};

fn count_in_drawer(game: &mut VoxelGame, x: i32, y: i32, z: i32, key: &str) -> u32 {
    let at = BlockPos::new(coord(x), coord(FLAT_SURFACE as i32 + y), coord(z));
    let id = game
        .items()
        .id(key)
        .unwrap_or_else(|| panic!("缺少物品 {key}"));
    let shelf = game
        .chest_at(at)
        .unwrap_or_else(|| panic!("成品柜 {at:?} 没搭好"));
    let shelf = shelf.read().unwrap();
    shelf.count_of(id.0)
}

#[test]
fn package_campus_outputs_mold_and_advanced_chips() {
    let dir = std::env::temp_dir().join(format!("mw-package-campus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_preset(
        &Models::default(),
        Some(dir.clone()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
        FLAT_PRESET,
    )
    .unwrap();
    ctx::hover(&mut game);
    let made = campus::raise(&mut game, "package").unwrap().unwrap();
    let ic_g2 = count_in_drawer(&mut game, -36, 1, -35, "ic_g2");
    let ic_g3 = count_in_drawer(&mut game, 38, 1, -116, "ic_g3");
    let ic_g4 = count_in_drawer(&mut game, 38, 1, -116, "ic_g4");
    assert!(
        made > 0 && ic_g2 > 0,
        "塑封测试成品柜：made={made} ic_g2={ic_g2}"
    );
    assert!(
        ic_g3 > 0 && ic_g4 > 0,
        "先进封装成品柜：ic_g3={ic_g3} ic_g4={ic_g4}"
    );
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
