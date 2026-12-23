//! 熔星炉部件的生存配方要真的进游戏载入的配方表，只查配方常量表查不出漏装。
#![cfg(feature = "factory")]

use mw_content::endgame_forge_recipes::FORGE_RECIPES;
use mw_mod_structure::{gyro_forge_blueprint, Slot};
use mw_play::VoxelGame;
use mw_world::BlockRegistry;
use std::collections::BTreeSet;

#[test]
fn every_forge_recipe_is_loaded_into_the_game() {
    let game = VoxelGame::open_with(&Default::default(), None, 7, Default::default()).unwrap();
    let missing: Vec<&str> = FORGE_RECIPES
        .iter()
        .filter(|&&(made, count, _)| {
            let id = game.items().id(made);
            !game.recipes().all().iter().any(|r| {
                r.station == "assembler"
                    && Some(r.output.item) == id
                    && u64::from(r.output.count) == count
            })
        })
        .map(|r| r.0)
        .collect();
    assert!(missing.is_empty(), "没有载入的配方：{missing:?}");
    let controller = game.items().id("star_forge_core_controller");
    assert!(game
        .recipes()
        .all()
        .iter()
        .any(|r| Some(r.output.item) == controller));
}

/// 三轴天仪的每一格至少有一种方块在生存里做得出来。
#[test]
fn every_cell_of_the_gyro_forge_can_be_made() {
    let game = VoxelGame::open_with(&Default::default(), None, 7, Default::default()).unwrap();
    let forge = gyro_forge_blueprint(game.registry()).unwrap();
    let mut kinds = BTreeSet::from([forge.controllers.clone()]);
    for cell in &forge.cells {
        let (Slot::Shell { allowed, .. } | Slot::Port { allowed, .. }) = &cell.slot;
        kinds.insert(allowed.clone());
    }
    let made = |key: &str| {
        let id = game.items().id(key);
        id.is_some()
            && game
                .recipes()
                .all()
                .iter()
                .any(|r| Some(r.output.item) == id)
    };
    for kind in kinds {
        let names = kind
            .iter()
            .map(|&b| game.registry().def(b).unwrap().name.clone());
        let names: Vec<String> = names.collect();
        let any = names.iter().any(|n| made(n.trim_start_matches("base:")));
        assert!(any, "{names:?} 没有配方");
    }
}
