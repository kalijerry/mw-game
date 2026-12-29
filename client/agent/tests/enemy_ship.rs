//! 敌舰无头客户端键鼠验收：造船出海越过安全区触发自然遭遇、交战炮击、存盘重开不丢不重。

use mw_agent::{handle, OpenOptions, Session};
use mw_play::i18n::tr;
use serde_json::{json, Value};

const WATER_Y: i64 = 67;

fn ok(session: &mut Session, req: Value) -> Value {
    let reply = handle(session, &req);
    assert_eq!(reply["ok"], true, "请求 {req} 失败：{reply}");
    reply
}

fn fill_water(session: &mut Session, x0: i64, x1: i64, z0: i64, z1: i64) {
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        let z_end = (z + 7).min(z1);
        while x <= x1 {
            let x_end = (x + 11).min(x1);
            // 先保证区块驻留（单块最多 12 * 4 * 8 = 384 <= 512 格，4 格深水防搁底）。
            let mid_x = (x + x_end) as f64 / 2.0;
            let mid_z = (z + z_end) as f64 / 2.0;
            ok(
                session,
                json!({"cmd": "agent.command", "text": format!("/tp {mid_x} {} {mid_z}", WATER_Y + 3)}),
            );
            ok(
                session,
                json!({
                    "cmd": "agent.set_blocks",
                    "min": [x, WATER_Y - 3, z],
                    "max": [x_end, WATER_Y, z_end],
                    "block": "water"
                }),
            );
            x = x_end + 1;
        }
        z = z_end + 1;
    }
}

#[test]
fn headless_sail_out_encounters_enemy_engages_and_persists_across_restart() {
    let dir = std::env::temp_dir().join(format!("mw-agent-enemy-ship-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let opts = OpenOptions {
        creative: true,
        flat: true,
        seed: Some(1),
        dir: Some(dir.clone()),
        ..OpenOptions::default()
    };
    let mut session = Session::open(&opts).unwrap();
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/clear"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/fly on"}),
    );

    // 在原点北侧（距原点 162..292 > SAFE_RADIUS 160）铺一条开阔航道与遭遇海域。
    fill_water(&mut session, -4, 4, -172, -156);
    fill_water(&mut session, -10, 10, -290, -264);
    fill_water(&mut session, -4, 4, -263, -173);

    // 在 z = -163 造一艘带发动机、双桨、重炮且船首朝北（-z）的玩家铁甲小艇。
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/tp 2.5 70 -163.5"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.set_blocks", "min": [-2, WATER_Y - 1, -169], "max": [2, WATER_Y, -159], "block": "iron_hull_welded"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.set_blocks", "min": [-1, WATER_Y, -168], "max": [1, WATER_Y, -160], "block": "air"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.set_blocks", "min": [-2, WATER_Y + 1, -169], "max": [2, WATER_Y + 1, -159], "block": "planks"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 0 {} -163 base:vehicle_core:south", WATER_Y + 2)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 0 {} -161 vehicle_engine", WATER_Y + 2)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock -1 {} -158 vehicle_propeller", WATER_Y)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 1 {} -158 vehicle_propeller", WATER_Y)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 0 {} -165 gun_loader", WATER_Y + 1)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 0 {} -165 gun_ring_heavy", WATER_Y + 2)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/setblock 0 {} -165 planks", WATER_Y + 3)}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.set_blocks", "min": [0, WATER_Y + 3, -169], "max": [0, WATER_Y + 3, -166], "block": "gun_barrel"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/give shell_heavy_ap 8"}),
    );

    // 键鼠启动船只并向前航行触发自然出海遭遇。
    ok(
        &mut session,
        json!({"cmd": "agent.look", "at": [0.5, WATER_Y as f64 + 2.5, -162.5]}),
    );
    ok(&mut session, json!({"cmd": "agent.act", "use": true}));
    let mut enemy_id = None;
    for _ in 0..8 {
        ok(
            &mut session,
            json!({"cmd": "agent.act", "forward": true, "seconds": 1.0}),
        );
        let fleet = session.game.fleet_overview();
        if fleet.len() >= 2 {
            enemy_id = fleet
                .iter()
                .find(|v| session.game.driving().map(|k| k.0) != Some(v.id))
                .map(|v| v.id);
            break;
        }
    }
    let enemy_id = enemy_id.expect("出海越过安全区后应在开阔水面自然遇到敌舰");
    let enemy_start = session
        .game
        .fleet_overview()
        .into_iter()
        .find(|v| v.id == enemy_id)
        .unwrap()
        .pos;

    // 持续航行一会儿，确认敌舰开始自主机动并进入交战。
    ok(
        &mut session,
        json!({"cmd": "agent.act", "forward": true, "seconds": 2.5}),
    );
    let enemy_after = session
        .game
        .fleet_overview()
        .into_iter()
        .find(|v| v.id == enemy_id)
        .unwrap();
    let moved = (enemy_after.pos[0] - enemy_start[0]).hypot(enemy_after.pos[2] - enemy_start[2]);
    assert!(
        moved > 0.2,
        "敌舰发现玩家后应自主机动：{enemy_start:?} -> {:?}",
        enemy_after.pos
    );

    // 下舵进入炮位，朝敌舰当前方向装填并开火。
    ok(&mut session, json!({"cmd": "agent.act", "sneak": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.5}));
    let ring = session
        .game
        .driving()
        .or_else(|| {
            session
                .game
                .vehicles()
                .into_iter()
                .find(|k| k.0 != enemy_id)
        })
        .expect("找不到玩家船");
    let my_pose = session.game.vehicle_pose(ring).expect("找不到玩家船姿态");
    // 玩家船首朝北（-z），座圈相对核心在 [0, 0, -2]，中心为 [0.5, 0.5, -1.5]。
    let seat_world = my_pose.point_out([0.5, 0.5, -1.5]);
    ok(&mut session, json!({"cmd": "agent.look", "at": seat_world}));
    ok(&mut session, json!({"cmd": "agent.act", "use": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.5}));
    let enter = tr("play.gun.enter");
    assert!(
        session.events.since(0).iter().any(|ev| ev.text == enter),
        "玩家应进入重炮炮位：{:?}",
        session.events.since(0)
    );

    let to_enemy = [
        enemy_after.pos[0] - my_pose.at[0],
        enemy_after.pos[2] - my_pose.at[2],
    ];
    let dist = to_enemy[0].hypot(to_enemy[1]);
    // 压近敌舰方向水平开火（重炮初速 81 m/s）。
    let pitch = (dist * 9.81 / (2.0 * 81.0 * 81.0)).clamp(0.0, 0.25);
    let yaw = to_enemy[0].atan2(-to_enemy[1]);
    ok(
        &mut session,
        json!({"cmd": "agent.look", "yaw": yaw, "pitch": pitch}),
    );
    ok(&mut session, json!({"cmd": "agent.act", "use": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 13.0}));
    ok(&mut session, json!({"cmd": "agent.act", "attack": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 3.0}));
    let firing = tr("play.gun.firing");
    let loaded = tr("play.gun.loaded");
    let events = session.events.since(0);
    assert!(
        events.iter().any(|ev| ev.text == loaded),
        "玩家应完成装填：{events:?}"
    );
    assert!(
        events.iter().any(|ev| ev.text == firing),
        "玩家应通过键鼠开火交战：{events:?}"
    );

    // 退出存盘并重开，验证战场不丢不重且同一扇区不重复刷出第二艘敌舰。
    let before_fleet = session.game.fleet_overview();
    let quit = ok(&mut session, json!({"cmd": "agent.quit"}));
    assert_eq!(quit["saved"], true, "{quit}");
    drop(session);

    let mut restored = Session::open(&opts).unwrap();
    ok(&mut restored, json!({"cmd": "agent.wait", "seconds": 3.0}));
    let after_fleet = restored.game.fleet_overview();
    assert_eq!(
        after_fleet.len(),
        before_fleet.len(),
        "读档后船队数量不应丢也不应重：{before_fleet:?} -> {after_fleet:?}"
    );
    assert!(
        after_fleet.iter().any(|v| v.id == enemy_id),
        "读档后同一艘敌舰仍在：{after_fleet:?}"
    );
    assert_eq!(
        after_fleet.len(),
        2,
        "开阔深水交战前不应出现额外碎片或重复遭遇：{after_fleet:?}"
    );
    drop(restored);
    let _ = std::fs::remove_dir_all(dir);
}
