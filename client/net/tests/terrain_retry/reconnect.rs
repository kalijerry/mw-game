//! 本地重连后应立即能读取旧落点周围的地形。

use super::{cell, open_saved_world, report_pose, wait};
use mw_net::{NetSession, SessionEvent, SessionState};
use mw_network::authority::NewWorldSpec;
use mw_play::VoxelGame;
use mw_world::{ChunkPos, ChunkSource};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::time::{Duration, Instant};

#[test]
fn local_reconnect_delivers_ground_at_the_previous_position_before_any_new_pose() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("world");
    let spec = NewWorldSpec {
        preset: FLAT_PRESET.to_owned(),
        ..NewWorldSpec::new(2026)
    };
    let (session, mut game) = open_saved_world(&dir, &spec, true);

    let home = receive_ground(&session, &mut game, "首次入场交付脚下地形", None);
    report_pose(&session, home);

    let target = [home[0] + 80.0, (FLAT_SURFACE + 1) as f64, home[2]];
    assert_ne!(underfoot(home).x, underfoot(target).x);
    let [x, y, z] = target;
    session.send_server_command(format!("/tp {x} {y} {z}"));
    receive_ground(&session, &mut game, "传送后交付脚下地形", Some(target));
    report_pose(&session, target);

    // 宿主在重连后先等地形，尚未重新报位置。
    session.set_pose(None);
    let reconnected_at = Instant::now();
    session.reconnect();
    let (mut spawned, mut connected, mut requested) = (false, false, false);
    while reconnected_at.elapsed() < Duration::from_secs(10) {
        for event in session.poll_events() {
            match event {
                SessionEvent::Spawn { feet } => {
                    assert_eq!(feet, target);
                    game.apply_remote_spawn(feet);
                    spawned = true;
                }
                SessionEvent::StateChanged(SessionState::Connected { .. }) => {
                    connected = true;
                }
                SessionEvent::ChunkUpdated { pos, chunk, .. } if spawned => {
                    game.apply_remote_chunk(pos, chunk);
                    if game.remote_ready() {
                        assert!(connected && game.is_chunk_loaded(underfoot(target)));
                        return;
                    }
                }
                _ => {}
            }
        }
        if spawned
            && connected
            && !requested
            && session
                .chunk_stats()
                .since_entry
                .is_some_and(|age| age <= reconnected_at.elapsed().as_secs_f64())
        {
            session.chunk_source().try_generate(underfoot(target));
            requested = true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!(
        "重连后没有脚下地形：落点 {spawned}，连接 {connected}，已请求 {requested}，统计 {:?}",
        session.chunk_stats()
    );
}

fn receive_ground(
    session: &NetSession,
    game: &mut VoxelGame,
    what: &str,
    expected: Option<[f64; 3]>,
) -> [f64; 3] {
    let mut spawn = None;
    wait(session, what, |event| match event {
        SessionEvent::Spawn { feet } => {
            if let Some(expected) = expected {
                assert_eq!(*feet, expected);
            }
            game.apply_remote_spawn(*feet);
            spawn = Some(*feet);
            session.set_pose(None);
            false
        }
        SessionEvent::ChunkUpdated { pos, chunk, .. } => {
            game.apply_remote_chunk(*pos, chunk.clone());
            spawn.is_some() && game.remote_ready()
        }
        _ => false,
    });
    spawn.unwrap()
}

fn underfoot([x, y, z]: [f64; 3]) -> ChunkPos {
    cell([x, y - 0.1, z]).chunk()
}
