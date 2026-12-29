//! 300ms 往返双端弱网验收：玩家开船与敌舰交战，两端看到一致的敌舰位置、炮塔、弹道与损伤。
//! 在 client 工作区运行：
//! cargo test --profile ci-test -p mw-net --test weak_enemy_ships -- --ignored --nocapture
#[allow(dead_code)]
mod vehicle_rig;

use glam::Vec3;
use mw_net::Mode;
use mw_network::netsim;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, Registry, AIR};
use std::collections::BTreeMap;
use vehicle_rig::{chunks, press, Client, Stage};

const WATER_Y: Coord = 6;

fn sea(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let mut map = BTreeMap::<ChunkPos, Chunk>::new();
    let mut put = |p: BlockPos, name: &str| {
        map.entry(p.chunk())
            .or_default()
            .set(p.local(), blocks.lookup(name).unwrap());
    };
    for c in chunks() {
        for x in 0..16 {
            for z in 0..16 {
                let bx = c.x * 16 + x;
                let bz = c.z * 16 + z;
                put(BlockPos::new(bx, 0, bz), "base:stone");
                for y in 1..=WATER_Y {
                    put(BlockPos::new(bx, y, bz), "base:water");
                }
            }
        }
    }
    // 玩家铁甲小艇停在北侧 z = -28，船首与前炮朝南（+z）对准敌舰。
    for x in -2..=2 {
        for z in -34..=-24 {
            put(BlockPos::new(x, WATER_Y, z), "base:planks");
            put(BlockPos::new(x, WATER_Y + 1, z), "base:planks");
        }
    }
    put(BlockPos::new(0, WATER_Y + 2, -29), "base:vehicle_core");
    put(BlockPos::new(0, WATER_Y + 1, -26), "base:gun_loader");
    put(BlockPos::new(0, WATER_Y + 2, -26), "base:gun_ring_light");
    put(BlockPos::new(0, WATER_Y + 3, -26), "base:planks");
    put(BlockPos::new(0, WATER_Y + 3, -25), "base:gun_barrel");
    put(BlockPos::new(0, WATER_Y + 3, -24), "base:gun_barrel");
    map
}

fn ship_cells(c: &Client, key_id: u32) -> BTreeMap<BlockPos, BlockId> {
    let Some(key) = c.game.vehicles().into_iter().find(|k| k.0 == key_id) else {
        return BTreeMap::new();
    };
    let mut cells = BTreeMap::new();
    for x in -6..=6 {
        for y in -5..=5 {
            for z in -10..=10 {
                let at = BlockPos::new(x, y, z);
                if let Some(block) = c.game.space_block(key, at).filter(|&b| b != AIR) {
                    cells.insert(at, block);
                }
            }
        }
    }
    cells
}

#[test]
#[ignore = "手动双端弱网验收"]
fn weak_enemy_ships_300ms_rtt() {
    let line = netsim::Line {
        rtt_ms: 300,
        loss: 0.,
        server_up_mbps: 0.,
        client_up_mbps: 0.,
    };
    let wanted = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "blocks",
    ];
    let mut packs = mw_play::pack_manifests_for(&Default::default()).unwrap();
    packs.retain(|m| wanted.contains(&m.id));
    let mut s = Stage::open_map(
        Mode::Quic,
        Some(line),
        None,
        sea,
        packs,
        [-2, WATER_Y + 2, -29],
    );
    let idle = FrameInput::default();
    let click = press(0., false, true);
    s.all[0].game.set_vehicle_tilt(false);

    s.run("双方进场并看到玩家小艇", idle, |all| {
        all.iter().all(|c| {
            c.ready
                && c.game
                    .block(BlockPos::new(0, WATER_Y + 2, -29))
                    .is_some_and(|b| b != AIR)
        })
    });
    let enemy_id = s
        .bus
        .stage(|scene| scene.spawn_enemy_ship([0, WATER_Y, 28], "patrol_sloop", 0, 42))
        .expect("spawn enemy ship");

    s.wait(idle, 1.0);
    s.all[0].look_at(Vec3::new(0.5, (WATER_Y + 2) as f32 + 0.5, -28.5));
    s.run(
        "玩家小艇出海且两端都收到敌舰与炮塔",
        click,
        |all| {
            all[0].game.driving().is_some()
                && all.iter().all(|c| {
                    c.game.vehicles().iter().any(|k| k.0 == enemy_id)
                        && c.guns.turrets.iter().any(|t| t.space == enemy_id)
                })
        },
    );

    let start_pos = s.all[0]
        .game
        .vehicles()
        .into_iter()
        .find(|k| k.0 == enemy_id)
        .and_then(|k| s.all[0].game.vehicle_pose(k))
        .unwrap()
        .at;
    let init_cells = ship_cells(&s.all[0], enemy_id);
    assert!(!init_cells.is_empty());
    assert_eq!(ship_cells(&s.all[1], enemy_id), init_cells);

    // 等敌舰在 300ms RTT 下自行开机走位并至少开出一炮，两端都要看见敌舰炮弹与移动。
    s.run(
        "敌舰自主机动并开火，两端均看到在飞炮弹",
        idle,
        |all| {
            all.iter().all(|c| {
                let moved = c
                    .game
                    .vehicles()
                    .into_iter()
                    .find(|k| k.0 == enemy_id)
                    .and_then(|k| c.game.vehicle_pose(k))
                    .is_some_and(|p| (p.at[0] - start_pos[0]).hypot(p.at[2] - start_pos[2]) > 0.5);
                let saw_shot = !c.shots.is_empty() || !c.guns.events.is_empty();
                moved && saw_shot
            })
        },
    );

    // 等位置与方块同步收敛，核对两端敌舰方块与姿态一致。
    s.wait(idle, 1.0);
    assert_eq!(
        ship_cells(&s.all[0], enemy_id),
        ship_cells(&s.all[1], enemy_id),
        "300ms 往返下两端看到的敌舰方块必须一致"
    );
    let pos_a = s.all[0]
        .game
        .vehicles()
        .into_iter()
        .find(|k| k.0 == enemy_id)
        .and_then(|k| s.all[0].game.vehicle_pose(k))
        .unwrap()
        .at;
    let pos_b = s.all[1]
        .game
        .vehicles()
        .into_iter()
        .find(|k| k.0 == enemy_id)
        .and_then(|k| s.all[1].game.vehicle_pose(k))
        .unwrap()
        .at;
    let drift = (pos_a[0] - pos_b[0]).hypot(pos_a[2] - pos_b[2]);
    assert!(
        drift < 6.0,
        "300ms 往返下两端敌舰位置差过大：{drift} ({pos_a:?} vs {pos_b:?})"
    );

    for c in &s.all {
        let tally = c.session.traffic().unwrap().peek("guns");
        assert!(
            tally.requests > 1 && tally.slowest.as_millis() >= 250,
            "未走真实 300ms RTT 链路：{tally:?}"
        );
    }
    println!(
        "往返 {} 毫秒，两端均看到敌舰 {enemy_id} 从 {start_pos:?} 机动至 {pos_a:?}/{pos_b:?}（差 {drift:.2} 格）并观测到开火",
        line.rtt_ms
    );
}
