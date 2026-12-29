//! 两个客户端各登一条船，炮手操作真实输入，核对两端收到同一命中及船体损伤。
//! 在 client 工作区运行 cargo test --profile ci-test -p mw-net --test weak_guns -- --ignored --nocapture。
#[allow(dead_code)]
mod vehicle_rig;

use glam::Vec3;
use mw_net::Mode;
use mw_network::netsim;
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::collections::BTreeMap;
use vehicle_rig::{chunks, press, Client, Stage};

/// 浅滩上两条搁底船。炮塔对准靶船尾墙，炮手站在座圈东侧。
fn range(blocks: &Registry, stern: &str) -> BTreeMap<ChunkPos, Chunk> {
    let mut map = BTreeMap::<ChunkPos, Chunk>::new();
    let mut put = |p: BlockPos, name: &str| {
        map.entry(p.chunk())
            .or_default()
            .set(p.local(), blocks.lookup(name).unwrap());
    };
    for c in chunks() {
        for x in 0..16 {
            for z in 0..16 {
                let at = BlockPos::new(c.x * 16 + x, 4, c.z * 16 + z);
                put(at, "base:stone");
                if (-6..=-1).contains(&at.x) && at.z >= 2 {
                    put(at.offset([0, 1, 0]), "base:water");
                }
            }
        }
    }
    for x in -6..=-1 {
        for z in (-5..=0).chain(2..=34) {
            put(BlockPos::new(x, 5, z), "base:planks");
        }
        for y in 6..=10 {
            put(BlockPos::new(x, y, 34), stern);
        }
    }
    for z in [-2, 3] {
        put(BlockPos::new(-2, 6, z), "base:vehicle_core");
    }
    put(BlockPos::new(-4, 6, -2), "base:gun_loader");
    put(BlockPos::new(-4, 7, -2), "base:gun_ring_light");
    put(BlockPos::new(-4, 8, -2), "base:planks");
    put(BlockPos::new(-4, 8, -1), "base:gun_barrel");
    put(BlockPos::new(-4, 8, 0), "base:gun_barrel");
    map
}

fn target_cells(c: &Client, target: u32) -> BTreeMap<BlockPos, BlockId> {
    let key = c
        .game
        .vehicles()
        .into_iter()
        .find(|k| k.0 == target)
        .unwrap();
    let mut cells = BTreeMap::new();
    for x in -6..=6 {
        for y in -2..=6 {
            for z in -36..=36 {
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
fn weak_guns() {
    fire_at("base:planks", false);
}

#[test]
#[ignore = "手动双端弱网装甲验收"]
fn weak_guns_armored() {
    fire_at("base:steel_hull_welded", true);
}

// 换船和切换炮位时，上一份可见玩家列表可能早于本次操作。
// 清掉观察端缓存，等服务端再次确认能看到炮手。按键只发一次。
fn confirm_gunner(s: &mut Stage) {
    s.all[1].others.clear();
    s.run("观察端重新看见炮手", FrameInput::default(), |all| {
        all[1].others.iter().any(|p| p.id == 1)
    });
}

fn fire_at(stern: &str, armored: bool) {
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
    assert_eq!(packs.len(), wanted.len());
    let mut s = Stage::open_map(
        Mode::Quic,
        Some(line),
        None,
        |blocks| range(blocks, stern),
        packs,
        [0, 4, 0],
    );
    let idle = FrameInput::default();
    let click = press(0., false, true);
    // 靶场用水平镜头，驾驶位随浪倾斜会把准星从尾墙带到船底。
    s.all[0].game.set_vehicle_tilt(false);
    s.run("双方进场", idle, |all| {
        all.iter().all(|c| {
            c.ready
                && !c.others.is_empty()
                && [-2, 3].into_iter().all(|z| {
                    c.game
                        .block(BlockPos::new(-2, 6, z))
                        .is_some_and(|b| b != AIR)
                })
        })
    });
    s.all[0]
        .session
        .send_server_command("/give shell_light_ap 1");
    s.run("发放炮弹", idle, |all| all[0].command.is_some());
    let (ok, message) = s.all[0].command.take().unwrap();
    assert!(ok, "{message}");
    s.all[1].look_at(Vec3::new(-1.5, 6.5, 3.5));
    s.all[1].frame(&click, 0.016);
    s.run("靶船出发", idle, |all| {
        all[1].game.driving().is_some() && all.iter().all(|c| c.game.vehicles().len() == 1)
    });
    let target_key = s.all[1].game.driving().unwrap();
    let target = target_key.0;
    // 木靶沿用下舵流程。装甲靶让观察端留在驾驶位，炮手随后进入炮位。
    if !armored {
        s.all[1].frame(&press(0., true, false), 0.016);
    }
    let target_driver = armored.then_some(target_key);
    s.wait(idle, 1.0);
    confirm_gunner(&mut s);
    s.all[0].look_at(Vec3::new(-1.5, 6.5, -1.5));
    s.run("两船出发，双方认出炮塔", click, |all| {
        all[0].game.driving().is_some()
            && all[1].game.driving() == target_driver
            && all
                .iter()
                .all(|c| c.game.vehicles().len() == 2 && c.guns.turrets.len() == 1)
    });
    let before = target_cells(&s.all[1], target);
    assert_eq!(before.len(), 6 * 33 + 6 * 5 + 1);
    assert_eq!(target_cells(&s.all[0], target), before);
    let damage = |c: &Client| c.game.hull_damage(target_key);
    if armored {
        let steel = s.all[1].game.registry().lookup(stern).unwrap();
        assert_eq!(
            before.values().filter(|&&block| block == steel).count(),
            6 * 5
        );
        assert_eq!(damage(&s.all[0]), (0, 0));
        assert_eq!(damage(&s.all[1]), (0, 0));
    }
    let gun = s.all[0].guns.turrets[0];
    let key = s.all[0].game.driving().unwrap();
    assert_eq!(gun.space, key.0);
    s.wait(idle, 1.0);
    let pose = s.all[0].game.vehicle_pose(key).unwrap();
    let center = pose.point_out(gun.ring.map(|v| v as f64 + 0.5));
    s.all[0].look_at(Vec3::from(center.map(|v| v as f32)));
    s.wait(idle, 0.1);
    s.wait(click, 0.1);
    assert!(!s.all[0].game.vehicle_pieces(1).is_empty(), "未进入炮位");
    // 向南微抬一度。两端都要看到炮管已经转向尾墙，不能只看装填完成。
    let look = &mut s.all[0].game.player_mut().look;
    look.yaw = std::f32::consts::PI;
    look.pitch = 1.0_f32.to_radians();
    let aimed = |all: &[Client; 2], breech| {
        all.iter().all(|c| {
            c.guns.turrets.iter().any(|t| {
                t.space == gun.space
                    && t.ring == gun.ring
                    && t.breech == breech
                    && t.left == 0
                    && t.pitch != 0
                    && c.game
                        .vehicle_pose(key)
                        .and_then(|pose| t.launch(pose))
                        .is_some_and(|flight| {
                            let [x, y, z] = flight.velocity;
                            z > 0. && x.abs() < 0.04 * z && (0.0..0.05).contains(&(y / z))
                        })
            })
        })
    };
    s.run("双方看见空膛炮管瞄准尾墙", idle, |all| {
        aimed(all, 0)
    });
    confirm_gunner(&mut s);
    s.run("装填与俯仰", click, |all| aimed(all, 1));
    confirm_gunner(&mut s);
    let shoot = FrameInput {
        attack_held: true,
        ..idle
    };
    s.wait(shoot, 0.03);
    s.run("同一发命中", idle, |all| {
        all.iter().all(|c| {
            c.guns
                .events
                .iter()
                .any(|e| e.kind == 2 && e.space == target)
        })
    });
    let hit = *s.all[0]
        .guns
        .events
        .iter()
        .find(|e| e.kind == 2 && e.space == target)
        .unwrap();
    assert!(s.all[1].guns.events.contains(&hit));
    println!("命中事件 {hit:?}");
    for c in &s.all {
        let tally = c.session.traffic().unwrap().peek("guns");
        assert!(
            tally.requests > 1 && tally.slowest.as_millis() >= 250,
            "{tally:?}"
        );
        assert!(c.shots.contains(&hit.id), "未收到在飞炮弹");
        assert_eq!(c.guns.turrets[0].breech, 0);
    }
    if armored {
        s.run("两端均同步到同一装甲伤损", idle, |all| {
            let gunner = damage(&all[0]);
            gunner != (0, 0)
                && gunner == damage(&all[1])
                && target_cells(&all[0], target) == target_cells(&all[1], target)
        });
        assert_eq!(s.all[1].game.driving(), target_driver);
        println!(
            "往返 {} 毫秒，双方看到炮弹 {} 于第 {} 步命中 {:?}，装甲伤损（受损格数、断缝数）为 {:?}",
            line.rtt_ms,
            hit.id,
            hit.step,
            hit.at,
            damage(&s.all[0])
        );
    } else {
        s.run("两端均同步到破洞", idle, |all| {
            all.iter()
                .all(|c| target_cells(c, target).len() == before.len() - 1)
        });
    }
    let after = target_cells(&s.all[0], target);
    assert_eq!(after, target_cells(&s.all[1], target));
    assert!(after
        .iter()
        .all(|(at, block)| before.get(at) == Some(block)));
    if !armored {
        let broken = before.keys().find(|&at| !after.contains_key(at)).unwrap();
        println!(
            "往返 {} 毫秒，双方看到炮弹 {} 于第 {} 步命中同一位置 {:?}，靶船从 {} 格减少一格，破洞在 {broken:?}",
            line.rtt_ms, hit.id, hit.step, hit.at, before.len()
        );
    }
}
