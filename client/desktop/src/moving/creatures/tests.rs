//! 合批的生物随世界一起清走。
use super::Creatures;
use crate::voxel_app::backdrop::clear_world_residuals;
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::RemoteActor;
use mw_world::environment::Environment;

#[test]
fn leaving_the_world_takes_the_batched_creatures_along() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    let (models, _) = crate::voxel_pack::models();
    let mut game = crate::test_game::blank(&models);
    crate::voxel_view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), Tier::Low)
        .unwrap();
    let kinds = game.actor_kind_table().names().iter();
    let kinds: Vec<String> = kinds
        .filter(|k| k.starts_with("base:fauna_"))
        .cloned()
        .collect();
    let actors = kinds.into_iter().zip(0..).map(|(kind, id)| RemoteActor {
        id,
        kind,
        pos_mm: [id as i64 * 2_000, 64_000, 0],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
        hurt_seq: 0,
        down: false,
    });
    let actors: Vec<_> = actors.collect();
    game.apply_remote_wildlife(1, 1, Environment::new(24_000).unwrap(), actors);
    let draws = game.actor_draws(&game.actor_instances(1.));
    let mut creatures = Creatures::default();
    creatures.show(Some(&mut gpu), &draws, [0., 66., 0.], &[], 1);
    assert!(gpu.voxels().unwrap().0.creature_count() > 0);
    assert!(creatures.frame.near.is_empty(), "低档不需要追踪倒影网格");

    clear_world_residuals(&mut gpu);

    assert_eq!(gpu.voxels().unwrap().0.creature_count(), 0);
}
