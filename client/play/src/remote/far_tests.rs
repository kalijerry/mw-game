//! 联机远景：服务端给了种子才有，没给就照旧没有。

use super::tests::remote;

#[test]
fn far_terrain_needs_the_seed_from_the_server() {
    let mut game = remote();
    assert!(game.far_terrain().is_none());
    game.set_remote_far(Some((42, 1, true)));
    let far = game.far_terrain().unwrap();
    assert_eq!(far.column(900, -1300).1, "base:grass");
    game.set_remote_far(None);
    assert!(game.far_terrain().is_none());
}

/// 生态名按服务端给的种子算，和用这个种子开的单机一样。
#[test]
fn biome_names_follow_the_seed_from_the_server() {
    let mut game = remote();
    let local = game.seed();
    let cells: Vec<_> = (0..64)
        .map(|i| mw_player::cell_at(glam::DVec3::new(f64::from(i) * 700., 64., 0.)))
        .collect();
    let names = |game: &crate::VoxelGame| -> Vec<_> {
        cells.iter().map(|&c| game.biome_label_at(c)).collect()
    };
    let before = names(&game);
    game.set_remote_far(Some((local + 1, 1, false)));
    assert_ne!(names(&game), before);
    game.set_remote_far(Some((local, 1, false)));
    assert_eq!(names(&game), before);
}

#[test]
fn a_world_seed_does_not_authorize_extra_remote_dimensions() {
    use mw_worldgen::dimension::DimensionId;
    let mut game = remote();
    game.set_remote_far(Some((42, 2, false)));
    assert!(game.far_terrain_cache_identity().is_some());
    game.enter_remote_dimension(&DimensionId::parse("base:outer_island").unwrap());
    game.set_remote_far(Some((42, 2, false)));
    assert!(game.far_terrain().is_none());
    assert!(game.far_terrain_cache_identity().is_none());
    game.enter_remote_dimension(&DimensionId::main());
    game.set_remote_far(Some((42, 2, false)));
    assert_eq!(game.far_terrain_cache_identity(), Some((42, 2, false)));
}
