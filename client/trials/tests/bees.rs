//! 蜂场起步场景：五种野蜂巢和木蜂箱都摆上了。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{coord, BlockPos, BlockRegistry};

#[test]
fn the_bee_trial_has_five_nests_and_a_hive() {
    let dir = std::env::temp_dir().join(format!("mw-trial-bees-{}", std::process::id()));
    mw_trials::build("bees", &dir).unwrap();
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open_with_packs(
        &Models::default(),
        Some(dir.clone()),
        1,
        cfg,
        WorldProfile::stable(),
        PackConfig::default(),
    )
    .unwrap();
    mw_showcase::ctx::settle(&mut game, 30);
    let feet = mw_player::cell_at(game.player().body.pos);
    let mut seen = std::collections::BTreeSet::new();
    for x in -6..=6 {
        for y in -2..=2 {
            for z in -6..=6 {
                let at = BlockPos::new(feet.x + coord(x), feet.y + coord(y), feet.z + coord(z));
                let name = game
                    .block(at)
                    .and_then(|b| game.registry().def(b).map(|d| d.name.clone()));
                if let Some(name) = name {
                    if name.starts_with("base:wild_hive_") || name == "base:apiary_wood" {
                        seen.insert(name);
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(seen.len(), 6, "{seen:?}");
}
