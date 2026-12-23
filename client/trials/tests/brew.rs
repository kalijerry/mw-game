//! 熬釜场景进场后：能出一瓶药；背包里的药剂饱着也能喝，喝下有增益。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_worldgen::FLAT_SURFACE;

#[test]
fn the_cauldron_bottles_a_potion() {
    let dir = std::env::temp_dir().join(format!("mw-trial-brew-{}", std::process::id()));
    mw_trials::build("brew", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with(&Models::default(), Some(dir.clone()), 1, cfg).unwrap();
    let pot = BlockPos::new(0, mw_world::coord(FLAT_SURFACE as i32 + 1), -3);
    mw_showcase::ctx::goto(&mut game, pot).unwrap();
    let page = game.site_page_at(pot).expect("熬釜页");
    let finish = page.actions.into_iter().find(|a| a.key == "finish");
    game.site_press(pot, &finish.expect("熬釜有出药按钮"))
        .unwrap();
    mw_showcase::ctx::settle(&mut game, 20);
    let page = game.site_page_at(pot).expect("熬釜页");
    assert!(
        page.actions
            .iter()
            .any(|a| mw_play::parse_take(&a.key).is_some()),
        "出药盘：{:?}",
        page.rows
    );
    std::fs::remove_dir_all(&dir).unwrap();
}
