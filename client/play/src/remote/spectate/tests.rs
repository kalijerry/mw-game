//! 旁观模式（调速、附身观察、潜行退出、屏蔽挖放）与冒险模式预测门禁单测。

use super::super::tests::remote;
use super::*;
use crate::remote_deaths::RemoteActor;
use mw_items::ItemStack;
use mw_world::{environment::Environment, BlockId, Chunk, ChunkPos};

#[test]
fn remote_status_parses_mode_and_hardcore_without_corrupting_diet() {
    let mut game = remote();
    game.apply_remote_status("18 12000\nstandard 15\nmode adventure\nhardcore 1");
    assert_eq!(game.remote_mode(), Some(Mode::Adventure));
    assert!(game.is_hardcore());
    assert!(game.vitals_view().hardcore);
    assert_eq!(game.hunger_view().bar, 15);

    game.apply_remote_status("20 15000\nstandard 20");
    assert_eq!(game.remote_mode(), Some(Mode::Survival));
    assert!(!game.is_hardcore());
    assert!(!game.vitals_view().hardcore);
    assert_eq!(game.hunger_view().bar, 20);
}

#[test]
fn spectator_speed_wheel_possess_and_exit_work() {
    let mut game = remote();
    game.set_noclip(true);
    assert!(game.player().body.noclip);
    assert!(game.player().body.flying);
    assert_eq!(game.spectator_speed_pct(), 100);
    assert_eq!(game.step_spectator_speed(1), 125);
    assert_eq!(game.step_spectator_speed(20), 400);
    assert_eq!(game.step_spectator_speed(-20), 25);

    let kind = "base:meadow_sheep".to_owned();
    game.apply_remote_wildlife(
        1,
        1,
        Environment::new(24_000).unwrap(),
        [RemoteActor {
            id: 77,
            kind: kind.clone(),
            pos_mm: [500, 0, -4_000],
            vel_mm_s: [0; 3],
            yaw_mdeg: 90_000,
            hurt_seq: 0,
            down: false,
        }],
    );
    assert_eq!(game.actor_instances(1.0).len(), 1, "测试生物应已装入远端表");
    game.player.teleport(DVec3::new(0.5, -1.0, 0.5));
    game.player.look.yaw = 0.0;
    game.player.look.pitch = 0.0;
    let mut out = mw_player::FrameOutput {
        steps: 0,
        report: Default::default(),
        camera: game.player.camera(),
        target: None,
        mining: MiningEvent::Break(mw_player::CellVec::new(0, 0, -2)),
        action: None,
    };
    let click = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    let (frame, _) = game.finish_spectator_frame(&click, &mut out, Vec::new(), 0.016);
    assert_eq!(frame.mining, MiningEvent::Idle);
    let (_, fwd, name) = game.spectate_view().expect("应附身前方实体");
    assert_eq!(name, kind);
    assert!((fwd.x - 1.0).abs() < 1e-4, "yaw=90° 应朝 +x，实际 {fwd:?}");

    // 实体朝向约定：0 朝 +z，180° 朝 -z；切维/重连调用 reset_remote_life 必须解除附身。
    let set_yaw = |g: &mut VoxelGame, seq: u64, yaw_mdeg: i32| {
        g.apply_remote_wildlife(
            seq,
            seq,
            Environment::new(24_000).unwrap(),
            [RemoteActor {
                id: 77,
                kind: kind.clone(),
                pos_mm: [500, 0, -4_000],
                vel_mm_s: [0; 3],
                yaw_mdeg,
                hurt_seq: 0,
                down: false,
            }],
        );
    };
    set_yaw(&mut game, 2, 0);
    let (_, fwd0, _) = game.spectate_view().expect("应仍附身实体");
    assert!((fwd0.z - 1.0).abs() < 1e-4, "yaw=0° 应朝 +z，实际 {fwd0:?}");
    set_yaw(&mut game, 3, 180_000);
    let (_, fwd180, _) = game.spectate_view().expect("应仍附身实体");
    assert!(
        (fwd180.z + 1.0).abs() < 1e-4,
        "yaw=180° 应朝 -z，实际 {fwd180:?}"
    );
    game.reset_remote_life();
    assert!(
        game.spectate_view().is_none(),
        "reset_remote_life 应解绑附身"
    );
    assert!(!game.life.spectate_attack_was_held);
    set_yaw(&mut game, 1, 0);
    assert!(game.spectate_view().is_none(), "复用同号实体不得自动复绑");

    game.life.spectate_target = Some(77);
    let sneak = FrameInput {
        movement: mw_player::MoveInput {
            sneak: true,
            ..Default::default()
        },
        ..FrameInput::default()
    };
    game.finish_spectator_frame(&sneak, &mut out, Vec::new(), 0.016);
    assert!(game.spectate_view().is_none());
}

#[test]
fn adventure_guards_check_can_destroy_and_can_place_on() {
    let mut game = remote();
    let stone = game.registry().lookup("base:stone").unwrap_or(BlockId(1));
    let mut chunk = Chunk::default();
    chunk.set(mw_world::LocalPos::new(1, 0, 1), stone);
    game.apply_remote_scene(ChunkPos::new(0, 0, 0), 1, chunk, []);
    let pos = BlockPos::new(1, 0, 1);

    let (items, _) = crate::default_items().unwrap();
    let mut inv = mw_items::PlayerInv::new();
    let pick = items.id("stone").unwrap();
    inv.inv.set(0, Some(ItemStack::new(pick, 1)));
    inv.select(0);
    let s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Adventure,
    };
    let hit = Hit {
        cell: mw_player::CellVec::new(1, 0, 1),
        normal: mw_player::CellVec::new(0, 1, 0),
        distance: 2.0,
    };
    assert!(!game.adventure_allows_break(pos, Some(&s)));
    assert!(!game.adventure_allows_place(Some(hit), Hand::Main, Some(&s)));

    let tagged = items
        .with_can_destroy(ItemStack::new(pick, 1), &["base:stone"])
        .unwrap();
    let tagged = items.with_can_place_on(tagged, &["stone"]).unwrap();
    s.inv.inv.set(0, Some(tagged));
    assert!(game.adventure_allows_break(pos, Some(&s)));
    assert!(game.adventure_allows_place(Some(hit), Hand::Main, Some(&s)));
}
