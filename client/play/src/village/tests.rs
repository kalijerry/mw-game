//! 单机村民避障与寻路测试：隔墙绕行、避开深水、与共用规则逐步一致。

use super::*;
use mw_stream::StreamConfig;
use mw_village::VILLAGER_ROAM_MM;
use mw_world::{BlockRegistry, Coord, AIR};

#[test]
fn singleplayer_villager_detours_wall_avoids_deep_water_and_matches_shared_rule() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let (items, _) = crate::default_items().unwrap();
    let mut inv = mw_items::PlayerInv::new();
    inv.sync(&items);
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let water = game.registry().lookup("base:water").unwrap();
    let feet = game.player().body.pos;
    let base_x = feet.x.floor() as Coord;
    let base_y = feet.y.floor() as Coord;
    let base_z = feet.z.floor() as Coord;

    // 清出平地：y < base_y 为实心石，y = base_y..base_y+4 为空气。
    // 同时把本测试范围内的区块提前载入，避免 set_block 落到未流式区块。
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let corners = [
        BlockPos::new(base_x - 6, base_y, base_z - 6),
        BlockPos::new(base_x + 12, base_y, base_z + 12),
    ];
    for _ in 0..200 {
        if corners.iter().all(|&p| game.block(p).is_some()) {
            break;
        }
        game.frame_with(&FrameInput::default(), 0.05, &mut s);
    }
    assert!(
        corners.iter().all(|&p| game.block(p).is_some()),
        "测试区域区块未能载入"
    );
    for dx in -6..=12 {
        for dz in -6..=12 {
            let x = base_x + dx;
            let z = base_z + dz;
            game.set_block(BlockPos::new(x, base_y - 1, z), stone);
            for dy in 0..4 {
                game.set_block(BlockPos::new(x, base_y + dy, z), AIR);
            }
        }
    }
    // 隔墙放在 dx = 4, dz = -2..=4；南侧 dz = 5..=8 挖深水池（只剩北侧干路）。
    for dz in -2..=4 {
        game.set_block(BlockPos::new(base_x + 4, base_y, base_z + dz), stone);
        game.set_block(BlockPos::new(base_x + 4, base_y + 1, base_z + dz), stone);
    }
    for dx in -4..=10 {
        for dz in 5..=8 {
            for dy in -3..=-1 {
                game.set_block(BlockPos::new(base_x + dx, base_y + dy, base_z + dz), water);
            }
        }
    }

    // 在墙东侧登记落脚点，然后把村民放在墙西侧（水平距 7 格 > 5 格）。
    let home = BlockPos::new(base_x + 8, base_y, base_z + 1);
    let home_arr = [home.x, home.y, home.z];
    let id = game.invite_villager(home).expect("单机能请来村民");
    let start_pos = [
        (base_x + 1) * 1_000 + 500,
        base_y * 1_000,
        (base_z + 1) * 1_000 + 500,
    ];
    game.dim.actors.set_actor_pose(
        id,
        ActorPose {
            pos_mm: start_pos,
            vel_mm_s: [0; 3],
            yaw_mdeg: 90_000,
        },
    );

    let seed = game.seed() as u64;
    let mut ref_pos = start_pos;
    let mut ref_yaw = 90_000;
    let mut reached = false;
    for step in 1..=700 {
        let before_ms = game.actor_sim_ms();
        let expected_now = (before_ms / VILLAGER_STEP_MS + 1) * VILLAGER_STEP_MS;
        game.frame_with(&FrameInput::default(), 0.05, &mut s);
        let rec = game.dim.actors.record(id).unwrap();
        let cells = |p: [Coord; 3]| {
            crate::actor_fall::creature_cell(game.dim.streamer.world(), &game.registry, p)
        };
        (ref_pos, ref_yaw) = walk_villager(
            Walker { seed, id },
            home_arr,
            expected_now,
            VILLAGER_STEP_MS,
            ref_pos,
            ref_yaw,
            &cells,
        );
        assert_eq!(
            rec.pose.pos_mm, ref_pos,
            "第 {step} 步单机位置与共用规则不一致"
        );
        assert_eq!(
            rec.pose.yaw_mdeg, ref_yaw,
            "第 {step} 步单机朝向与共用规则不一致"
        );
        assert!(
            !mw_behavior::wet(&cells, rec.pose.pos_mm),
            "第 {step} 步走进深水：{:?}",
            rec.pose.pos_mm
        );
        let dx = (rec.pose.pos_mm[0] - (home.x * 1_000 + 500)) as f64;
        let dz = (rec.pose.pos_mm[2] - (home.z * 1_000 + 500)) as f64;
        if dx.hypot(dz) <= VILLAGER_ROAM_MM as f64 {
            reached = true;
            break;
        }
    }
    assert!(reached, "单机村民没能绕过墙并避开深水回到落脚点");
}
