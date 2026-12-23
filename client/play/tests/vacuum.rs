//! 吸物箱从真实方块事件和玩家输入进入单机模拟，在掉落实体与共享箱子之间转移。
#![cfg(feature = "factory")]

mod actions_kit;

use actions_kit::{cfg, Rig};
use mw_play::{Mode, VoxelGame};
use mw_world::{BlockPos, AIR};
use std::time::Duration;

fn place(rig: &mut Rig) {
    rig.game
        .set_block(rig.floor, rig.block("base:chest_vacuum"))
        .unwrap();
    rig.game.frame(&Default::default(), 0.);
}

fn nearby(at: BlockPos, dx: f32) -> [f32; 3] {
    [at.x as f32 + dx + 0.5, at.y as f32 + 1.5, at.z as f32 + 0.5]
}

#[test]
fn save_between_pulses_keeps_the_deadline_and_removal_does_not_leave_a_collector() {
    let dir = std::env::temp_dir().join(format!("mw-play-vacuum-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut rig = Rig::open(Some(dir.clone()), Mode::Survival);
    place(&mut rig);
    let at = rig.floor;
    let block = rig.block("base:chest_vacuum");
    rig.game
        .set_vacuum_filter(at, Some(vec!["stone".into()]))
        .unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 2.), "stone", 7));
    rig.game.frame(&Default::default(), 0.375);
    let before = rig.game.global_time_ms();
    rig.game.save().unwrap();
    drop(rig);
    let mut g = VoxelGame::open(Some(dir.clone()), 2026, cfg()).unwrap();
    for _ in 0..500 {
        g.frame(&Default::default(), 0.);
        if g.block(at) == Some(block) {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(g.global_time_ms(), before);
    assert_eq!(g.vacuum_filter(at).unwrap(), ["stone"]);
    let chest = g.chest_at(at).unwrap();
    g.frame(&Default::default(), 0.0625);
    assert_eq!(chest.read().unwrap().total(), 0);
    g.frame(&Default::default(), 0.0625);
    assert_eq!(chest.read().unwrap().total(), 7);
    g.set_block(at, AIR).unwrap();
    g.save().unwrap(); // 还没有运行下一帧。
    assert!(g.vacuum_filter(at).is_none());
    g.frame(&Default::default(), 1.);
    assert_eq!(g.loose_items().map(|d| d.count).sum::<u32>(), 7);
    assert!(g.chest_at(at).is_none());
    drop(g);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn first_frame_counts_toward_the_period_and_disabled_logistics_cannot_absorb() {
    let mut rig = Rig::new(Mode::Survival);
    let at = rig.floor;
    rig.game
        .set_block(at, rig.block("base:chest_vacuum"))
        .unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 2));
    rig.game.frame(&Default::default(), 0.5);
    let chest = rig.game.chest_at(at).unwrap();
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, Some(vec![])).unwrap();
    assert!(rig.game.drop_by_key(nearby(at, 1.), "coal", 3));
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    rig.game.set_vacuum_filter(at, None).unwrap();
    rig.game
        .disable_module(mw_mod_logistics::LOGISTICS_ID)
        .unwrap();
    rig.game.frame(&Default::default(), 0.5);
    assert_eq!(chest.read().unwrap().total(), 2);
    assert_eq!(rig.game.loose_items().next().unwrap().count, 3);
}
