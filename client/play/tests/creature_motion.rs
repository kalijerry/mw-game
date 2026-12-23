//! 被打死的生物先倒下再消失。只查画面数据，用一个联机端照服务端的说法摆生物，不开服务。
#![cfg(feature = "combat")]

mod kit;

use kit::blank_remote;
use mw_play::{FxEvent, RemoteActor, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_world::{environment::Environment, BlockRegistry, Chunk, ChunkPos, LocalPos};
use std::time::Duration;

/// 装好脚下的石面，远端帧才会推进。
fn ready() -> VoxelGame {
    let mut game = blank_remote(&Default::default());
    game.apply_remote_spawn([2.5, 16., 3.5]);
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 15, z), stone);
        }
    }
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), floor);
    game
}

#[test]
fn a_cleared_mob_topples_before_it_is_gone() {
    let mut game = ready();
    let env = || Environment::new(24_000).unwrap();
    let id = 7;
    let mob = RemoteActor {
        id,
        kind: MOB_WANDERER_KIND.to_owned(),
        pos_mm: [2_500, 16_000, 1_500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
        hurt_seq: 0,
        down: false,
    };
    game.apply_remote_wildlife(1, 1, env(), [mob]);
    game.frame(&FrameInput::default(), 0.01);
    game.note_remote_deaths(&[(1, id)]);
    game.apply_remote_wildlife(2, 2, env(), []);
    assert!(game.actor_record(id).is_none());
    std::thread::sleep(Duration::from_millis(250));
    let draws = game.actor_draws(&game.actor_instances(1.0));
    let fallen = draws.iter().find(|d| d.actor.id == id).expect("还在往下倒");
    assert!(fallen.tip.roll > 0.3, "歪了 {}", fallen.tip.roll);
    assert!(
        fallen.hurt > 0.9,
        "倒地阶段应保持满强度红闪: {}",
        fallen.hurt
    );
    std::thread::sleep(Duration::from_millis(400));
    let draws = game.actor_draws(&game.actor_instances(1.0));
    let fading = draws
        .iter()
        .find(|d| d.actor.id == id)
        .expect("正在下沉缩小");
    assert!(fading.tip.sink > 0.0, "下沉量应 > 0: {}", fading.tip.sink);
    assert!(
        fading.tip.shrink > 0.0,
        "缩小量应 > 0: {}",
        fading.tip.shrink
    );
    std::thread::sleep(Duration::from_millis(450));
    let out = game.frame(&FrameInput::default(), 0.01);
    let draws = game.actor_draws(&game.actor_instances(1.0));
    assert!(draws.iter().all(|d| d.actor.id != id), "1.0 s 动画完就消失");
    assert!(
        out.fx_events
            .iter()
            .any(|e| matches!(e, FxEvent::ActorDeath { .. })),
        "结束时应发射死亡烟团事件"
    );
}
