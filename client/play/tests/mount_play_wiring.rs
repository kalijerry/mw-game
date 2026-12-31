//! 坐骑与轻便载具在 `mw-play` 层的接线集成测试：
//! 覆盖上下载具/坐骑、座位判定、异常目标与拒收、短暂掉线容忍、灯具与远坐标 64 位 `Coord` 确定性。

use glam::DVec3;
use mw_play::{Mode, PackConfig, RemoteActor, RemoteCmd, Survival, Tell, VoxelGame, WANDERER_KIND};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_transport::{
    cart_container_slots, is_cart_kind, is_rideable_cart, item_of, BOAT_KIND, BOAT_SEAT_UP,
    CART_CHEST_KIND, CART_FURNACE_KIND, CART_HOPPER_KIND, CART_KIND, CART_SEAT_UP, CART_TNT_KIND,
    MOUNT_HOST_KIND, MOUNT_KIND, MOUNT_SEAT_UP, SADDLE_ITEM,
};
use mw_world::{
    coord, environment::Environment, BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, Coord,
    LocalPos,
};
use std::sync::Arc;

const FAR_X: Coord = coord(1_000_000_000);
const FAR_Z: Coord = coord(-1_000_000_000);
const BASE_Y: Coord = coord(16);

struct PendingSource;
impl ChunkSource for PendingSource {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("测试必须显式安装远端区块")
    }
    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }
    fn deferred(&self) -> bool {
        true
    }
}

fn open_far_game() -> VoxelGame {
    let cfg = StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..Default::default()
    };
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(PendingSource),
        glam::Vec3::ZERO,
        cfg,
        PackConfig::default(),
    )
    .unwrap();
    game.apply_remote_spawn([
        (FAR_X + 2) as f64 + 0.5,
        BASE_Y as f64,
        (FAR_Z + 4) as f64 + 0.5,
    ]);
    let stone = game.registry().lookup("base:stone").unwrap();
    let origin = BlockPos::new(FAR_X, BASE_Y, FAR_Z).chunk();
    for dx in -1..=1 {
        for dz in -1..=1 {
            let mut floor = Chunk::default();
            for lx in 0..16u8 {
                for lz in 0..16u8 {
                    floor.set(LocalPos::new(lx, 15, lz), stone);
                }
            }
            game.apply_remote_chunk(ChunkPos::new(origin.x + dx, 0, origin.z + dz), floor);
            game.apply_remote_chunk(
                ChunkPos::new(origin.x + dx, 1, origin.z + dz),
                Chunk::default(),
            );
        }
    }
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!(game.remote_ready());
    game
}

fn far_actor(id: u64, kind: &str, dx: Coord, dz: Coord) -> RemoteActor {
    RemoteActor {
        id,
        kind: kind.to_owned(),
        pos_mm: [
            (FAR_X + dx) * 1000 + 500,
            BASE_Y * 1000,
            (FAR_Z + dz) * 1000 + 500,
        ],
        vel_mm_s: [0; 3],
        yaw_mdeg: 0,
        hurt_seq: 0,
        down: false,
    }
}

fn push<const N: usize>(game: &mut VoxelGame, serial: u64, all: [RemoteActor; N]) {
    game.apply_remote_wildlife(serial, 1, Environment::new(24_000).unwrap(), all);
}

fn cmd(op: u8, id: u64) -> RemoteCmd {
    RemoteCmd::Boat {
        op,
        id,
        pos_mm: [0; 3],
    }
}

fn aim_at(game: &mut VoxelGame, id: u64) {
    let all = game.actor_instances(1.0);
    let at = DVec3::from(all.iter().find(|a| a.id == id).unwrap().pos);
    let to = (at + DVec3::Y * 0.5 - game.player().camera().eye).as_vec3();
    game.player_mut().look.yaw = to.x.atan2(-to.z);
    game.player_mut().look.pitch = to.y.atan2(to.x.hypot(to.z));
}

fn actor_pos(a: &RemoteActor) -> DVec3 {
    DVec3::from(a.pos_mm.map(|v| v as f64 / 1000.0))
}

#[test]
fn mount_board_dismount_seat_and_refusal_at_far_coord() {
    let mut game = open_far_game();
    let mount = far_actor(11, MOUNT_KIND, 2, 2);
    let mount_pos = actor_pos(&mount);
    push(&mut game, 1, [mount]);
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!(!game.board(999) && game.riding().is_none());
    game.dismount();
    assert!(game.remote_use_cmds().is_empty());
    // 联机远端实体存于 remote_life 而非本地 actors 台账，seated_at 不误判远端坐姿。
    assert!(!game.seated_at(None, mount_pos + DVec3::new(1.5, 0.0, 0.0)));
    assert!(!game.seated_at(None, mount_pos + DVec3::Y * f64::from(MOUNT_SEAT_UP)));
    assert_eq!(game.actor_instances(1.0).len(), 1);
    assert!(game.board(11) && game.riding() == Some(11));
    assert_eq!(game.remote_use_cmds(), [cmd(1, 11)]);
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!((game.player().body.pos.y - (BASE_Y as f64 + f64::from(MOUNT_SEAT_UP))).abs() < 0.05);
    game.remote_refused(Tell::Board);
    assert_eq!(game.riding(), None);
    assert!(game.board(11));
    let _ = game.remote_use_cmds();
    let _ = game.frame(&FrameInput::default(), 0.05);
    let mut sneak = FrameInput::default();
    sneak.movement.sneak = true;
    let _ = game.frame(&sneak, 0.05);
    assert_eq!(game.riding(), None);
    assert_eq!(game.remote_use_cmds(), [cmd(2, 11)]);
}

#[test]
fn vehicle_kinds_reject_invalid_targets_and_distinguish_seats() {
    let mut game = open_far_game();
    let boat = far_actor(1, BOAT_KIND, 2, 2);
    let cart = far_actor(2, CART_KIND, 4, 2);
    let host = far_actor(3, MOUNT_HOST_KIND, 6, 2);
    let nomad = far_actor(4, WANDERER_KIND, 8, 2);
    let (boat_p, cart_p, host_p) = (actor_pos(&boat), actor_pos(&cart), actor_pos(&host));
    push(&mut game, 1, [boat, cart, host, nomad]);
    let _ = game.frame(&FrameInput::default(), 0.05);
    assert!(!game.board(3) && !game.board(4) && game.riding().is_none());
    assert!(game.remote_use_cmds().is_empty());
    assert_eq!(game.actor_instances(1.0).len(), 4);
    assert!(!game.seated_at(None, boat_p + DVec3::Y * f64::from(BOAT_SEAT_UP)));
    assert!(!game.seated_at(None, cart_p + DVec3::Y * f64::from(CART_SEAT_UP)));
    assert!(!game.seated_at(None, host_p));
    for k in [
        CART_CHEST_KIND,
        CART_HOPPER_KIND,
        CART_FURNACE_KIND,
        CART_TNT_KIND,
    ] {
        assert!(is_cart_kind(k) && !is_rideable_cart(k));
    }
    assert!(is_rideable_cart(CART_KIND));
    assert_eq!(cart_container_slots(CART_CHEST_KIND), 27);
    assert_eq!(
        (
            cart_container_slots(CART_HOPPER_KIND),
            cart_container_slots(CART_KIND)
        ),
        (5, 0)
    );
    assert_eq!(
        (item_of(WANDERER_KIND), item_of(MOUNT_HOST_KIND)),
        (None, None)
    );
}

#[cfg(feature = "husbandry")]
#[test]
fn saddle_and_take_commands_wire_against_mount_and_host() {
    use mw_items::{ItemStack, PlayerInv};
    let mut game = open_far_game();
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    inv.inv
        .set(0, Some(ItemStack::new(items.id(SADDLE_ITEM).unwrap(), 1)));
    let (inv_r, items_r, mode) = (&mut inv, &items, Mode::Survival);
    let mut s = Survival {
        inv: inv_r,
        items: items_r,
        mode,
    };
    let (idle, use_btn) = (
        FrameInput::default(),
        FrameInput {
            use_pressed: true,
            ..Default::default()
        },
    );
    push(&mut game, 1, [far_actor(5, MOUNT_HOST_KIND, 2, 2)]);
    let _ = game.frame_with(&idle, 0.05, &mut s);
    aim_at(&mut game, 5);
    let _ = game.frame_with(&use_btn, 0.05, &mut s);
    assert!(game.remote_use_cmds().contains(&cmd(5, 5)) && game.riding().is_none());
    push(&mut game, 2, [far_actor(6, MOUNT_KIND, 2, 2)]);
    let _ = game.frame_with(&idle, 0.05, &mut s);
    aim_at(&mut game, 6);
    let _ = game.frame_with(&use_btn, 0.05, &mut s);
    assert_eq!(game.riding(), Some(6));
    let _ = game.frame_with(&idle, 0.05, &mut s);
    let mut sneak = idle;
    sneak.movement.sneak = true;
    let _ = game.frame_with(&sneak, 0.05, &mut s);
    assert_eq!(game.riding(), None);
    let _ = game.remote_use_cmds();
    aim_at(&mut game, 6);
    let take = FrameInput {
        attack_held: true,
        ..Default::default()
    };
    let _ = game.frame_with(&take, 0.05, &mut s);
    assert!(game.remote_use_cmds().contains(&cmd(3, 6)));
}

#[test]
fn ridden_mount_survives_brief_drop_and_dismounts_after_timeout() {
    let mut game = open_far_game();
    push(&mut game, 1, [far_actor(12, MOUNT_KIND, 2, 2)]);
    assert!(game.board(12));
    let step = |g: &mut VoxelGame, n: u32| {
        for _ in 0..n {
            let _ = g.frame(&FrameInput::default(), 0.05);
        }
    };
    push(&mut game, 2, []);
    step(&mut game, 200);
    push(&mut game, 3, []);
    step(&mut game, 1);
    assert_eq!(game.riding(), Some(12));
    push(&mut game, 4, [far_actor(12, MOUNT_KIND, 2, 2)]);
    step(&mut game, 20);
    assert_eq!(game.riding(), Some(12));
    push(&mut game, 5, []);
    step(&mut game, 310);
    push(&mut game, 6, []);
    step(&mut game, 1);
    assert_eq!(game.riding(), None);
}

#[test]
fn mount_drive_sync_is_deterministic_at_far_coord() {
    let run = || {
        let mut game = open_far_game();
        push(&mut game, 1, [far_actor(21, MOUNT_KIND, 2, 2)]);
        assert!(game.board(21));
        for i in 0..40u32 {
            let mut input = FrameInput::default();
            input.movement.forward = 1.0;
            input.movement.right = if i < 20 { 0.25 } else { -0.25 };
            input.movement.jump = i == 10;
            let _ = game.frame(&input, 0.05);
        }
        let pose = game
            .actor_instances(1.0)
            .into_iter()
            .find(|a| a.id == 21)
            .unwrap();
        (game.player().body.pos, pose.pos, pose.yaw)
    };
    assert_eq!(run(), run());
}

#[test]
fn remote_vehicle_frame_rejects_foreign_dimension_and_lamps_stay_empty_without_signals() {
    let mut game = open_far_game();
    let wrong_dim = mw_fleet::VehicleFrame {
        now_ms: 1_000,
        dim: "base:void".into(),
        ..Default::default()
    };
    assert!(game.apply_remote_vehicles(&wrong_dim).is_empty());
    let sx = (FAR_X + 2) as f64 + 0.5;
    let sz = (FAR_Z + 4) as f64 + 0.5;
    let mut count = 0usize;
    game.circuit_lamps(DVec3::new(sx, BASE_Y as f64, sz), |_, _, _, _| count += 1);
    assert_eq!(count, 0);
}
