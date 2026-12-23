//! 联机的船：上船发命令、划船在本机算，服务端拒绝后下船。

use super::super::tests::remote;
use super::*;
use crate::remote_life::RemoteActor;
use mw_transport::BOAT_KIND;
use mw_world::{environment::Environment, Chunk, ChunkPos};

fn ship() -> RemoteActor {
    RemoteActor {
        id: 9,
        kind: BOAT_KIND.to_owned(),
        pos_mm: [2_500, 16_000, 2_000],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
        hurt_seq: 0,
    }
}

fn tell<const N: usize>(game: &mut VoxelGame, serial: u64, all: [RemoteActor; N]) {
    game.apply_remote_wildlife(serial, 1, Environment::new(24_000).unwrap(), all);
}

#[test]
fn boarding_sends_commands_rows_locally_and_refusal_dismounts() {
    let mut game = remote();
    game.apply_remote_spawn([2.5, 16., 3.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    tell(&mut game, 1, [ship()]);
    assert!(game.board(9));
    assert_eq!(
        game.remote_use_cmds(),
        [RemoteCmd::Boat {
            op: BOARD,
            id: 9,
            pos_mm: [0; 3]
        }]
    );
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert_eq!(game.riding(), Some(9));
    // 自己坐的船按本机状态画：空中会下落，服务端那份还在原处。
    assert!(game.actor_instances(1.0)[0].pos[1] < 16.0);
    game.remote_refused(Tell::Board);
    assert_eq!(game.riding(), None);
}

#[test]
fn a_ridden_boat_missing_from_the_list_for_a_moment_keeps_its_rider() {
    let mut game = remote();
    game.apply_remote_spawn([2.5, 16., 3.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    tell(&mut game, 1, [ship()]);
    assert!(game.board(9));
    let frames = |game: &mut VoxelGame, n: u32| {
        for _ in 0..n {
            let _ = game.frame(&FrameInput::default(), 0.05);
        }
    };
    // 越过区块边界：名单里空了十秒又回来。
    tell(&mut game, 2, []);
    frames(&mut game, 200);
    tell(&mut game, 3, []);
    frames(&mut game, 1);
    assert_eq!(game.riding(), Some(9));
    tell(&mut game, 4, [ship()]);
    frames(&mut game, 200);
    assert_eq!(game.riding(), Some(9));
    // 一直不回来才算没了。
    tell(&mut game, 5, []);
    frames(&mut game, 310);
    tell(&mut game, 6, []);
    frames(&mut game, 1);
    assert_eq!(game.riding(), None);
}
