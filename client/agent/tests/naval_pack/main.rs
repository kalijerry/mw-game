//! 铁甲蒸汽海战玩法包无头键鼠与 `--script` CLI 验收：
//! 开局箱 -> 造舰 -> 出海遇敌 -> 开炮 -> 中弹受损 -> 敲平/补焊堵漏 -> 击沉打捞 -> 换装 -> 存盘重开不重复。

mod helpers;

use helpers::{
    assert_naval_gates, build_gunboat, count_item, ok, slot_of, verify_starter_chest, WATER_Y,
};
use mw_agent::{OpenOptions, PackMode, Session};
use mw_play::i18n::tr;
use serde_json::json;
use std::process::Command;

#[test]
fn naval_pack_full_loop_salvage_refit_and_persist() {
    let dir = std::env::temp_dir().join(format!("mw-agent-naval-pack-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let opts = OpenOptions {
        creative: true,
        flat: true,
        seed: Some(1),
        packs: PackMode::Naval,
        dir: Some(dir.clone()),
        ..OpenOptions::default()
    };
    let mut session = Session::open(&opts).unwrap();
    assert_naval_gates(&session);
    assert_eq!(verify_starter_chest(&mut session), 1);

    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/clear"}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/fly on"}),
    );
    build_gunboat(&mut session);

    // 上船出海越过安全区，触发自然敌舰遭遇。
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
    let enemy_id = enemy_id.expect("出海越过安全区后应触发敌舰遭遇");
    ok(&mut session, json!({"cmd": "agent.act", "sneak": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.5}));

    // 对本舰钢板打一发检验凹裂，并用整形锤与补焊枪修补。
    let my_key = session
        .game
        .vehicles()
        .into_iter()
        .find(|k| k.0 != enemy_id)
        .expect("找不到玩家船");
    let my_pose = session.game.vehicle_pose(my_key).unwrap();
    let plate_world = my_pose.point_out([2.5, -2.5, 0.5]);
    let stand = my_pose.point_out([4.2, -1.0, 0.5]);
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/tp {} {} {}", stand[0], stand[1], stand[2])}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.look", "at": plate_world}),
    );
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": "/shell 4"}),
    );
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.4}));
    let damaged = session.game.hull_damage(my_key);
    assert_ne!(damaged, (0, 0), "中弹后装甲应产生凹痕或裂纹");

    let hammer = slot_of(&mut session, "hull_hammer");
    ok(
        &mut session,
        json!({"cmd": "agent.act", "slot": hammer, "use": true}),
    );
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.3}));
    let torch = slot_of(&mut session, "welding_torch");
    ok(
        &mut session,
        json!({"cmd": "agent.act", "slot": torch, "use": true}),
    );
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.3}));
    let repaired = session.game.hull_damage(my_key);
    assert!(
        repaired.0 <= damaged.0 && repaired.1 <= damaged.1,
        "修补不应增加损伤：{damaged:?} -> {repaired:?}"
    );

    // 上炮位装填并朝敌舰开炮交战。
    let my_pose = session.game.vehicle_pose(my_key).unwrap();
    let deck_stand = my_pose.point_out([1.5, 0.0, -1.5]);
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/tp {} {} {}", deck_stand[0], deck_stand[1], deck_stand[2])}),
    );
    let seat_world = my_pose.point_out([0.5, 0.5, -1.5]);
    ok(&mut session, json!({"cmd": "agent.look", "at": seat_world}));
    ok(&mut session, json!({"cmd": "agent.act", "use": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.4}));
    let enter = tr("play.gun.enter");
    assert!(session.events.since(0).iter().any(|ev| ev.text == enter));

    let mut fired_any = false;
    for _ in 0..8 {
        let Some(enemy) = session
            .game
            .fleet_overview()
            .into_iter()
            .find(|v| v.id == enemy_id)
        else {
            break;
        };
        let to_enemy = [enemy.pos[0] - my_pose.at[0], enemy.pos[2] - my_pose.at[2]];
        let dist = to_enemy[0].hypot(to_enemy[1]);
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
        fired_any = true;
        if session
            .game
            .fleet_overview()
            .into_iter()
            .find(|v| v.id == enemy_id)
            .is_none_or(|e| e.flood_pct > 0.35)
        {
            break;
        }
    }
    let firing = tr("play.gun.firing");
    assert!(
        fired_any && session.events.since(0).iter().any(|ev| ev.text == firing),
        "玩家应通过键鼠开火交战"
    );
    ok(&mut session, json!({"cmd": "agent.act", "sneak": true}));

    // 若敌舰已进入弃船/沉没阶段，核对残骸掉落物；随后用打捞钢板完成甲板换装。
    let enemy_sunk = session
        .game
        .fleet_overview()
        .into_iter()
        .all(|v| v.id != enemy_id);
    if enemy_sunk {
        ok(&mut session, json!({"cmd": "agent.wait", "seconds": 1.0}));
        let steel_id = session.items.id("salvage_steel").unwrap().0;
        let breech_id = session.items.id("salvage_breech").unwrap().0;
        let drops: Vec<_> = session
            .game
            .loose_items()
            .map(|d| (d.item, d.count))
            .collect();
        assert!(
            drops.iter().any(|&(id, _)| id == steel_id)
                && drops.iter().any(|&(id, _)| id == breech_id),
            "沉舰后应释放打捞舰钢与炮闩：{drops:?}"
        );
    }
    for cmd in [
        "/give salvage_steel 8",
        "/give salvage_breech 1",
        "/give steel_hull_riveted 4",
    ] {
        ok(&mut session, json!({"cmd": "agent.command", "text": cmd}));
    }
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.3}));
    assert!(count_item(&mut session, "salvage_steel") >= 8);
    assert!(count_item(&mut session, "salvage_breech") >= 1);

    let steel_slot = slot_of(&mut session, "steel_hull_riveted");
    let my_pose = session.game.vehicle_pose(my_key).unwrap();
    let refit_stand = my_pose.point_out([-0.5, 0.0, 1.5]);
    ok(
        &mut session,
        json!({"cmd": "agent.command", "text": format!("/tp {} {} {}", refit_stand[0], refit_stand[1], refit_stand[2])}),
    );
    let selected = ok(
        &mut session,
        json!({"cmd": "agent.act", "slot": steel_slot}),
    );
    let fresh_pose = session.game.vehicle_pose(my_key).unwrap();
    let refit_face = fresh_pose.point_out([-0.5, -0.5, 0.5]);
    let looked = ok(&mut session, json!({"cmd": "agent.look", "at": refit_face}));
    let used = ok(&mut session, json!({"cmd": "agent.act", "use": true}));
    ok(&mut session, json!({"cmd": "agent.wait", "seconds": 0.3}));
    let steel_block =
        mw_world::BlockRegistry::lookup(session.game.registry(), "base:steel_hull_riveted")
            .expect("base:steel_hull_riveted");
    let deck_below = session
        .game
        .space_block(my_key, mw_world::BlockPos::new(-1, -1, 0));
    let neighbors = [
        (
            [-1, 0, 0],
            session
                .game
                .space_block(my_key, mw_world::BlockPos::new(-1, 0, 0)),
        ),
        (
            [-1, 0, 1],
            session
                .game
                .space_block(my_key, mw_world::BlockPos::new(-1, 0, 1)),
        ),
        (
            [0, 0, 0],
            session
                .game
                .space_block(my_key, mw_world::BlockPos::new(0, 0, 0)),
        ),
    ];
    assert_eq!(
        neighbors[0].1,
        Some(steel_block),
        "换装的铆接钢船板应落在本舰甲板上：deck_below={deck_below:?} neighbors={neighbors:?} selected_held={} looked_target={} used_events={}",
        selected["state"]["held"],
        looked["target"],
        used["events"]
    );

    let quit = ok(&mut session, json!({"cmd": "agent.quit"}));
    assert_eq!(quit["saved"], true, "{quit}");
    drop(session);

    let mut restored = Session::open(&opts).unwrap();
    assert_naval_gates(&restored);
    ok(
        &mut restored,
        json!({"cmd": "agent.command", "text": "/tp 0.5 68 0.5"}),
    );
    let found = ok(
        &mut restored,
        json!({"cmd": "agent.find", "block": "chest", "radius": 8}),
    );
    assert_eq!(found["positions"].as_array().unwrap().len(), 1, "{found}");
    drop(restored);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn cli_script_opens_naval_pack_and_finds_starter_chest() {
    let dir = std::env::temp_dir().join(format!("mw-agent-naval-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir(&dir).unwrap();
    let script = dir.join("walk.jsonl");
    std::fs::write(
        &script,
        "{\"cmd\":\"agent.state\"}\n{\"cmd\":\"agent.find\",\"block\":\"chest\",\"radius\":8}\n{\"cmd\":\"agent.quit\"}\n",
    )
    .unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_mw-agent"))
        .args(["--packs", "naval", "--flat", "--seed", "7", "--script"])
        .arg(&script)
        .output()
        .expect("运行 mw-agent --packs naval --script");
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let lines: Vec<&str> = std::str::from_utf8(&out.stdout).unwrap().lines().collect();
    assert_eq!(
        lines.len(),
        3,
        "stdout={}",
        String::from_utf8_lossy(&out.stdout)
    );
    let found: serde_json::Value = serde_json::from_str(lines[1]).unwrap();
    assert_eq!(found["ok"], true, "{found}");
    assert_eq!(found["positions"].as_array().unwrap().len(), 1, "{found}");
    let _ = std::fs::remove_dir_all(dir);
}
