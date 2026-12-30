//! 从真实本地权威服务重取一块暂时读不出的地形。

use super::{cell, open_saved_world, report_pose, wait, wait_for_stats};
use mw_net::SessionEvent;
use mw_network::authority::NewWorldSpec;
use mw_world::ChunkSource;

#[test]
fn local_nearby_terrain_is_retried_after_the_save_is_readable_again() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("world");
    let (session, mut game) = open_saved_world(&dir, &NewWorldSpec::new(2026), false);

    let mut feet = None;
    wait(&session, "落点和脚下地形", |event| {
        match event {
            SessionEvent::Spawn { feet: at } => {
                game.apply_remote_spawn(*at);
                feet = Some(*at);
            }
            SessionEvent::ChunkUpdated { pos, chunk, .. } => {
                game.apply_remote_chunk(*pos, chunk.clone());
            }
            _ => {}
        }
        feet.is_some_and(|[x, y, z]| game.is_chunk_loaded(cell([x, y - 0.1, z]).chunk()))
    });
    let feet = feet.unwrap();
    report_pose(&session, feet);
    let target = cell(feet).chunk().offset([2, 0, 0]);
    assert!(!game.is_chunk_loaded(target));

    // 只移走本次测试世界的元数据。已驻留的出生区块仍可用，新区块会走严格读盘。
    let meta = dir.join("world.txt");
    let aside = dir.join("world.unavailable");
    std::fs::rename(&meta, &aside).unwrap();
    session.chunk_source().try_generate(target);
    let failed = wait_for_stats(&session, "读盘失败和原因", |stats| {
        stats.unreadable > 0 && stats.unreadable_reason.is_some()
    });
    std::fs::rename(&aside, &meta).unwrap();

    assert_eq!((failed.received, failed.rejected), (0, 0));
    let reason = failed.unreadable_reason.unwrap();
    assert!(reason.starts_with(mw_network::UNREADABLE_NOTICE));
    let label = format!("区块 {}, {}, {}", target.x, target.y, target.z);
    assert!(reason.contains(&label), "{reason}");

    // 不改变位姿，也不再次报需求；让原来的请求恢复并进入游戏世界。
    wait(&session, "元数据恢复后交付新区块", |event| match event {
        SessionEvent::ChunkUpdated { pos, chunk, .. } if *pos == target => {
            game.apply_remote_chunk(*pos, chunk.clone());
            true
        }
        _ => false,
    });
    assert!(game.is_chunk_loaded(target));
}
