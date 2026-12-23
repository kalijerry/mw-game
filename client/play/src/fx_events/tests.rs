//! 统一表现事件单元测试：远端破坏差分去重、爆炸事件与受击/死亡事件钩子。

use super::*;
use crate::game::VoxelGame;
use mw_player::Camera;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

#[test]
fn remote_break_deduplicates_local_prediction_and_emits_other_players() {
    let cfg = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::new(7, cfg).unwrap();
    let stone = g.registry().lookup("base:stone").unwrap();
    g.fx.note_local_break([1, 2, 3]);
    g.fx.note_remote_break([1, 2, 3], stone);
    g.fx.note_remote_break([4, 5, 6], stone);
    g.emit_actor_hit_fx([2.0, 3.0, 4.0]);
    g.emit_actor_death_fx([5.0, 6.0, 7.0]);

    let cam = Camera {
        eye: glam::DVec3::ZERO,
        yaw: 0.0,
        pitch: 0.0,
        fov_scale: 1.0,
    };
    let events = g.collect_fx_events(FxInputs {
        mining: MiningEvent::Idle,
        pre_break: None,
        placed: None,
        space_cue: None,
        entered_liquid: true,
        left_liquid: false,
        died: false,
        camera: &cam,
    });
    assert!(events.iter().any(|e| matches!(
        e,
        FxEvent::BlockBreak { at, name, .. }
            if *at == [4.5, 5.5, 6.5] && name == "base:stone"
    )));
    assert!(!events
        .iter()
        .any(|e| matches!(e, FxEvent::BlockBreak { at, .. } if *at == [1.5, 2.5, 3.5])));
    assert!(events.iter().any(|e| matches!(e, FxEvent::ActorHit { .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, FxEvent::ActorDeath { .. })));
    assert!(events
        .iter()
        .any(|e| matches!(e, FxEvent::WaterEnter { .. })));

    let _ = BlockPos::new(0, 0, 0);
}

fn collect_now(g: &mut VoxelGame) -> Vec<FxEvent> {
    let cam = g.player().camera();
    g.collect_fx_events(FxInputs {
        mining: MiningEvent::Idle,
        pre_break: None,
        placed: None,
        space_cue: None,
        entered_liquid: false,
        left_liquid: false,
        died: false,
        camera: &cam,
    })
}

fn remote_game() -> VoxelGame {
    struct NoGen;
    impl mw_world::ChunkSource for NoGen {
        fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
            mw_world::Chunk::default()
        }
        fn try_generate(&self, _: mw_world::ChunkPos) -> Option<mw_world::Chunk> {
            None
        }
        fn deferred(&self) -> bool {
            true
        }
    }
    VoxelGame::open_remote(
        &mw_scene::voxel::models::Models::default(),
        std::sync::Arc::new(NoGen),
        glam::Vec3::ZERO,
        StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        crate::PackConfig::default(),
    )
    .unwrap()
}

#[test]
fn mp_initial_low_hp_status_suppresses_phantom_hurt_and_knockback() {
    let mut g = remote_game();
    g.apply_remote_spawn([4.0, 64.0, 4.0]);
    // 同步前即使先跑了一帧表现采集，也不得把默认满血写入基线。
    assert!(collect_now(&mut g).is_empty());

    // 首份服务端快照就是低血量且带一条旧受击序号：只同步血量/饮食与序号，不弹受击也不击退。
    g.apply_remote_status("12 15000\nstandard 18\nhurt 4 mob 3 4000 2500 0 1 6000 64000 4000");
    assert_eq!(g.vitals_view().health, 12);
    assert_eq!(g.hunger_view().bar, 18);
    assert_eq!(g.player().body.vel, glam::Vec3::ZERO);
    let events = collect_now(&mut g);
    assert!(
        !events.iter().any(|e| matches!(e, FxEvent::Hurt { .. })),
        "联机初始低血量同步不得误报受击: {events:?}"
    );
}

#[test]
fn mp_hurt_sync_applies_knockback_deduplicates_and_resets_on_respawn() {
    let mut g = remote_game();
    g.apply_remote_spawn([4.0, 64.0, 4.0]);
    g.apply_remote_status("20 15000\nstandard 20");
    assert!(collect_now(&mut g).is_empty());

    // 新受击序号：施加击退并只发一条带扣血量和来源方向的 Hurt，不与血量差分重复。
    g.apply_remote_status("16 15000\nstandard 20\nhurt 1 mob 4 4500 2770 0 1 2500 64000 4000");
    assert!(g.player().body.vel.x > 4.0 && g.player().body.vel.y > 2.5);
    let hurts: Vec<_> = collect_now(&mut g)
        .into_iter()
        .filter(|e| matches!(e, FxEvent::Hurt { .. }))
        .collect();
    assert_eq!(hurts.len(), 1, "单次受击只能发射一条 Hurt: {hurts:?}");
    assert!(matches!(
        hurts[0],
        FxEvent::Hurt {
            amount: 4,
            from: Some([x, y, z]),
            ..
        } if (x - 2.5).abs() < 1e-3 && (y - 64.0).abs() < 1e-3 && (z - 4.0).abs() < 1e-3
    ));

    // 同一序号再次到达（例如饱腹刷新）：忽略，不得重复击退或重发 Hurt。
    g.player_mut().body.vel = glam::Vec3::ZERO;
    g.apply_remote_status("16 15000\nstandard 19\nhurt 1 mob 4 4500 2770 0 1 2500 64000 4000");
    assert_eq!(g.player().body.vel, glam::Vec3::ZERO);
    assert!(!collect_now(&mut g)
        .iter()
        .any(|e| matches!(e, FxEvent::Hurt { .. })));

    // 重生清零联机受击序号，重生后的新首包不误报，新 seq 1 可正常触发。
    g.remote_death(None, mw_vitals::DamageSource::Lava);
    g.remote_respawned();
    g.apply_remote_spawn([4.0, 64.0, 4.0]);
    g.apply_remote_status("20 15000\nstandard 20");
    assert!(collect_now(&mut g).is_empty());
    g.apply_remote_status("18 15000\nstandard 20\nhurt 1 fall 2 0 0 0 0 0 0 0");
    let after_respawn: Vec<_> = collect_now(&mut g)
        .into_iter()
        .filter(|e| matches!(e, FxEvent::Hurt { .. }))
        .collect();
    assert!(matches!(
        after_respawn.as_slice(),
        [FxEvent::Hurt {
            amount: 2,
            from: None,
            ..
        }]
    ));
}
