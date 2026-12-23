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
        down: false,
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

/// 点鞍、上坐骑、骑上一格高的台阶、潜行下来、取鞍：各发各的命令，骑行在本机算。
#[cfg(feature = "husbandry")]
#[test]
fn a_saddle_click_riding_up_a_step_and_taking_it_back() {
    use mw_items::{ItemStack, PlayerInv};
    use mw_transport::MOUNT_KIND;
    use mw_world::{BlockRegistry, LocalPos};

    let mut game = remote();
    game.apply_remote_spawn([2.5, 16., 13.5]);
    let stone = game.registry().lookup("base:stone").unwrap();
    for cz in [-1, 0] {
        let (mut floor, mut upper) = (Chunk::default(), Chunk::default());
        for x in 0..16u8 {
            for z in 0..16u8 {
                floor.set(LocalPos::new(x, 15, z), stone);
                // 从 z = 7 往北地面高一格。
                if cz < 0 || z <= 6 {
                    upper.set(LocalPos::new(x, 0, z), stone);
                }
            }
        }
        game.apply_remote_chunk(ChunkPos::new(0, 0, cz), floor);
        game.apply_remote_chunk(ChunkPos::new(0, 1, cz), upper);
    }
    let animal = |id: u64, kind: &str| RemoteActor {
        id,
        kind: kind.to_owned(),
        pos_mm: [2_500, 16_000, 11_500],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
        hurt_seq: 0,
        down: false,
    };
    let (items, _) = crate::default_items().unwrap();
    let saddle = items.id(SADDLE_ITEM).unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv.set(0, Some(ItemStack::new(saddle, 1)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: crate::Mode::Survival,
    };
    let aim = |game: &mut VoxelGame, id: u64| {
        let all = game.actor_instances(1.0);
        let at = glam::DVec3::from(all.iter().find(|a| a.id == id).unwrap().pos);
        let to = (at + glam::DVec3::Y * 0.5 - game.player().camera().eye).as_vec3();
        game.player_mut().look.yaw = to.x.atan2(-to.z);
        game.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
    };
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let sent = |game: &mut VoxelGame, op: u8, id: u64| {
        let want = RemoteCmd::Boat {
            op,
            id,
            pos_mm: [0; 3],
        };
        game.remote_use_cmds().contains(&want)
    };

    tell(&mut game, 1, [animal(5, MOUNT_HOST_KIND)]);
    let _ = game.frame_with(&FrameInput::default(), 0.05, &mut s);
    aim(&mut game, 5);
    let _ = game.frame_with(&click, 0.05, &mut s);
    assert!(sent(&mut game, SADDLE, 5));
    assert_eq!(game.riding(), None);

    tell(&mut game, 2, [animal(6, MOUNT_KIND)]);
    let _ = game.frame_with(&FrameInput::default(), 0.05, &mut s);
    aim(&mut game, 6);
    let _ = game.frame_with(&click, 0.05, &mut s);
    assert_eq!(game.riding(), Some(6), "骑上了");
    // 上去时朝向跟着视线，坐骑朝北。
    let mut walk = FrameInput::default();
    walk.movement.forward = 1.0;
    for _ in 0..30 {
        let _ = game.frame_with(&walk, 0.05, &mut s);
    }
    let at = game.player().body.pos;
    assert!(at.z < 6.0, "{at}");
    assert!((at.y - 18.1).abs() < 0.05, "骑着上了台阶 {at}");

    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let _ = game.frame_with(&sneak, 0.05, &mut s);
    assert_eq!(game.riding(), None);
    for _ in 0..20 {
        let _ = game.frame_with(&FrameInput::default(), 0.05, &mut s);
    }
    let _ = game.remote_use_cmds();
    aim(&mut game, 6);
    let hit = FrameInput {
        attack_held: true,
        ..FrameInput::default()
    };
    let _ = game.frame_with(&hit, 0.05, &mut s);
    assert!(sent(&mut game, TAKE, 6));
}
