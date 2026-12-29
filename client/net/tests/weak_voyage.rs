//! 300 毫秒往返的实服航行，双端核对遇敌、双方命中及炮击后的船体。
#[allow(dead_code)]
mod vehicle_rig;
mod voyage_sea;

use glam::{DQuat, DVec3, Vec2};
use mw_net::Mode;
use mw_network::{authority::GunState, netsim};
use mw_player::FrameInput;
use mw_world::{BlockId, BlockPos, AIR};
use std::collections::BTreeMap;
use std::f32::consts::{PI, TAU};
use vehicle_rig::{press, Client, Stage};

const CORE: BlockPos = BlockPos::new(-3, 9, 0);

const LINE: netsim::Line = netsim::Line {
    rtt_ms: 300,
    loss: 0.0,
    server_up_mbps: 0.0,
    client_up_mbps: 0.0,
};

/// 鼠标增量走和桌面相同的输入路径。
fn look(client: &mut Client, direction: DVec3) {
    let d = direction.as_vec3();
    let player = client.game.player();
    let yaw = (d.x.atan2(-d.z) - player.look.yaw + PI).rem_euclid(TAU) - PI;
    let pitch = d.y.atan2(d.x.hypot(d.z)) - player.look.pitch;
    let input = FrameInput {
        mouse_delta: Vec2::new(yaw, -pitch) / player.cfg.sensitivity,
        ..FrameInput::default()
    };
    client.frame(&input, 0.016);
}

fn look_at(client: &mut Client, at: DVec3) {
    let way = at - client.game.player().camera().eye;
    look(client, way);
}

fn gun(c: &Client, ship: u32) -> Option<GunState> {
    c.guns.turrets.iter().find(|g| g.space == ship).copied()
}

fn rival(c: &Client, own: u32) -> Option<u32> {
    let keys = c.game.vehicles();
    (keys.len() == 2)
        .then(|| keys.into_iter().find(|k| k.0 != own).map(|k| k.0))
        .flatten()
}

fn hull(c: &Client, ship: u32) -> BTreeMap<BlockPos, BlockId> {
    let Some(key) = c.game.vehicles().into_iter().find(|k| k.0 == ship) else {
        return BTreeMap::new();
    };
    let mut cells = BTreeMap::new();
    for x in -8..=8 {
        for y in -6..=6 {
            for z in -12..=12 {
                let p = BlockPos::new(x, y, z);
                if let Some(b) = c.game.space_block(key, p).filter(|&b| b != AIR) {
                    cells.insert(p, b);
                }
            }
        }
    }
    cells
}

/// 按观察到的舰首和速度估计约一个往返后的舷侧位置，再留出炮弹下坠量。
fn engage(s: &mut Stage, own: u32, enemy: u32, target: BlockPos) {
    let idle = FrameInput::default();
    let aim = |c: &Client| {
        let keys = c.game.vehicles();
        let pose = |ship| {
            let key = *keys.iter().find(|k| k.0 == ship).unwrap();
            c.game.vehicle_pose(key).unwrap()
        };
        let g = gun(c, own).expect("玩家炮塔完好");
        let us = pose(own);
        let them = pose(enemy);
        let mut pivot = g.ring.map(|v| v as f64 + 0.5);
        pivot[1] += 1.0;
        let pivot = DVec3::from(us.point_out(pivot));
        let cell = [target.x, target.y, target.z].map(|v| v as f64 + 0.5);
        let relative = DVec3::from(them.way_out(cell));
        let enemy_at = DVec3::from(them.at);
        let speed = 70.0 + 5.0 * f64::from(g.barrel);
        let flight = ((enemy_at + relative).distance(pivot) - 2.5).max(0.0) / speed;
        let lead = f64::from(LINE.rtt_ms) / 1000.0 + flight;
        let future = enemy_at
            + DVec3::from(them.velocity) * lead
            + DQuat::from_scaled_axis(DVec3::from(them.spin) * lead) * relative;
        let toward = future - pivot - DVec3::from(us.surface_velocity(pivot.to_array())) * flight
            + DVec3::Y * (4.9 * flight * flight);
        ((g, us), toward.normalize())
    };
    // 瞄准意图节流，留时间让权威炮管转到位。观察端也要看到装好穿甲弹。
    for _ in 0..8 {
        let (_, way) = aim(&s.all[0]);
        look(&mut s.all[0], way);
        s.wait(idle, 0.45);
        let ((gun, pose), want) = aim(&s.all[0]);
        let launch = gun.launch(pose).unwrap();
        let muzzle = DVec3::from(launch.at.from_origin([0.0; 3]));
        let dir = (DVec3::from(launch.velocity)
            - DVec3::from(pose.surface_velocity(muzzle.to_array())))
        .normalize();
        if dir.angle_between(want) < 0.025 {
            return;
        }
    }
    panic!("权威炮管未转到敌舰方向");
}

#[test]
#[ignore = "手动双端弱网出海验收"]
fn weak_voyage() {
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
        Some(LINE),
        None,
        voyage_sea::sea,
        packs,
        [1, 8, 0],
    );
    let idle = FrameInput::default();
    let click = press(0.0, false, true);
    s.all[0].game.set_vehicle_tilt(false);
    s.run("双方进场", idle, |all| {
        all.iter().all(|c| {
            c.ready && !c.others.is_empty() && c.game.block(CORE).is_some_and(|b| b != AIR)
        })
    });
    // 炮弹是测试场物资，出航和炮战全由客户端按键产生。
    s.all[0]
        .session
        .send_server_command("/give shell_light_ap 1");
    s.run("测试场补给", idle, |all| all[0].command.is_some());
    let (ok, message) = s.all[0].command.take().unwrap();
    assert!(ok, "{message}");
    look_at(
        &mut s.all[0],
        DVec3::from([CORE.x, CORE.y, CORE.z].map(|v| v as f64 + 0.5)),
    );
    s.run("右键离泊，双方认出玩家船炮塔", click, |all| {
        all[0].game.driving().is_some()
            && all
                .iter()
                .all(|c| c.game.vehicles().len() == 1 && c.guns.turrets.len() == 1)
    });
    eprintln!("离泊 {:?}", s.all[0].game.fleet_overview());
    let key = s.all[0].game.driving().unwrap();
    let own = key.0;
    let from = s.all[1].game.vehicle_pose(key).unwrap().at;
    s.wait(idle, 0.4);
    assert!(s.all.iter().all(|c| c.game.vehicles().len() == 1));
    for _ in 0..14 {
        s.wait(press(1., false, false), 0.45);

        let moved = s.all[1]
            .game
            .vehicle_pose(key)
            .is_some_and(|p| p.at[2] < from[2] - 0.4);
        if moved && rival(&s.all[0], own).is_some_and(|id| rival(&s.all[1], own) == Some(id)) {
            break;
        }
    }
    assert!(s.all[1].game.vehicle_pose(key).unwrap().at[2] < from[2] - 0.4);
    let enemy = rival(&s.all[0], own).unwrap();
    assert_eq!(rival(&s.all[1], own), Some(enemy));
    s.run("双方收到同一敌舰的炮位和船体", idle, |all| {
        let before = hull(&all[0], enemy);
        !before.is_empty()
            && before == hull(&all[1], enemy)
            && all.iter().all(|c| gun(c, enemy).is_some())
    });
    eprintln!(
        "遇敌 {:?} {:?}",
        s.all[0].game.fleet_overview(),
        s.all[0].guns.turrets
    );
    let before = hull(&s.all[0], enemy);
    s.wait(idle, 0.6);
    voyage_sea::return_fire(&mut s, own);
    let ring = gun(&s.all[0], own).unwrap().ring;
    let pose = s.all[0].game.vehicle_pose(key).unwrap();
    let center = DVec3::from(pose.point_out(ring.map(|v| v as f64 + 0.5)));
    look_at(&mut s.all[0], center);
    s.wait(idle, 0.1);
    s.wait(click, 0.1);
    assert!(!s.all[0].game.vehicle_pieces(1).is_empty(), "未进入炮位");
    s.run("双方看见玩家炮装好", click, |all| {
        all.iter()
            .all(|c| gun(c, own).is_some_and(|g| g.breech == 1 && g.left == 0))
    });
    let target = BlockPos::new(3, -1, -4);
    assert!(before.contains_key(&target));
    eprintln!(
        "准备还击 {:?} {:?}",
        s.all[0].game.fleet_overview(),
        s.all[0].guns.turrets
    );
    engage(&mut s, own, enemy, target);
    let attack = FrameInput {
        attack_held: true,
        ..idle
    };
    s.wait(attack, 0.03);
    s.run("两端收到同一发炮弹的命中", idle, |all| {
        all[0]
            .guns
            .events
            .iter()
            .any(|e| e.kind == 2 && e.space == enemy && all[1].guns.events.contains(e))
    });
    let hit = *s.all[0]
        .guns
        .events
        .iter()
        .find(|e| e.kind == 2 && e.space == enemy && s.all[1].guns.events.contains(e))
        .unwrap();
    s.run("两端同步到同样的破洞", idle, |all| {
        let after = hull(&all[0], enemy);
        !after.is_empty() && after.len() < before.len() && after == hull(&all[1], enemy)
    });
    let after = hull(&s.all[0], enemy);
    assert!(after.iter().all(|(at, b)| before.get(at) == Some(b)));
    for c in &s.all {
        let traffic = c.session.traffic().unwrap().peek("guns");
        assert!(
            traffic.requests > 1 && traffic.slowest.as_millis() >= 250,
            "{traffic:?}"
        );
        assert_eq!(gun(c, own).unwrap().breech, 0);
    }
    println!(
        "模拟往返 {} 毫秒：双方发现舰号 {enemy}，看到同一命中 {hit:?}，敌舰从 {} 格减至 {} 格",
        LINE.rtt_ms,
        before.len(),
        after.len()
    );
}
