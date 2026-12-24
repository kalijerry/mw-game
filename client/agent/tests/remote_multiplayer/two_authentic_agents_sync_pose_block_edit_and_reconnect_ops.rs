//! 从 `remote_multiplayer` 拆出：`two_authentic_agents_sync_pose_block_edit_and_reconnect`。

use super::*;

#[test]
fn two_authentic_agents_sync_pose_block_edit_and_reconnect() {
    let (_dir, host, addr) = start_lan_host();
    let mut a = open_guest(&addr, "alice", AgentProfile::Authentic);
    let mut b = open_guest(&addr, "bob", AgentProfile::Authentic);

    // 1. 双向建连并互相可见（验证 authentic 不泄露原始 player/target 字段）。
    wait_until(
        &mut a,
        &mut b,
        "双方互相可见",
        Duration::from_secs(15),
        |a, b| {
            let sa = handle(a, &json!({"cmd": "agent.state"}));
            let sb = handle(b, &json!({"cmd": "agent.state"}));
            assert_eq!(sa["multiplayer"], json!(true));
            assert_eq!(sa["clock_mode"], json!("realtime"));
            assert!(
                sa.get("player").is_none()
                    && sa.get("target").is_none()
                    && sa.get("target_actor").is_none()
            );
            let roster_ok = sa["roster"].as_array().is_some_and(|list| {
                list.iter()
                    .all(|n| n.as_str().is_some_and(|s| !s.starts_with("player-")))
            });
            assert!(roster_ok, "roster 不得泄露内部数字 ID：{sa}");
            peer_named(&sa, "bob").is_some() && peer_named(&sb, "alice").is_some()
        },
    );

    // 2. realtime 时钟随墙钟推进。
    let t0 = a.clock_ms();
    std::thread::sleep(Duration::from_millis(60));
    assert!(a.clock_ms() > t0, "联机 realtime 时钟必须在等待期间前进");

    // 3. 移动与朝向同步：甲转向并向前走，乙在 peers 中观察到位置变化。
    let sa0 = handle(&mut a, &json!({"cmd": "agent.state"}));
    let p0 = sa0["egocentric"]["position"].as_array().unwrap().clone();
    let (x0, z0) = (p0[0].as_f64().unwrap(), p0[2].as_f64().unwrap());
    assert_eq!(
        handle(
            &mut a,
            &json!({"cmd": "agent.look", "yaw": 0.6, "pitch": -0.2})
        )["ok"],
        json!(true)
    );
    assert_eq!(
        handle(
            &mut a,
            &json!({"cmd": "agent.act", "forward": true, "seconds": 0.6})
        )["ok"],
        json!(true)
    );
    wait_until(
        &mut a,
        &mut b,
        "乙观察到甲位移同步",
        Duration::from_secs(15),
        |_a, b| {
            let sb = handle(b, &json!({"cmd": "agent.state"}));
            let Some(alice) = peer_named(&sb, "alice") else {
                return false;
            };
            let pos = alice["pos"].as_array().unwrap();
            let dist = ((pos[0].as_f64().unwrap() - x0).powi(2)
                + (pos[2].as_f64().unwrap() - z0).powi(2))
            .sqrt();
            dist > 0.3
        },
    );

    // 4. 方块修改同步：等甲停稳后向下看准星目标格并挖掘，乙世界内同格变为空气。
    assert_eq!(
        handle(&mut a, &json!({"cmd": "agent.wait", "seconds": 0.6}))["ok"],
        json!(true)
    );
    assert_eq!(
        handle(
            &mut a,
            &json!({"cmd": "agent.look", "yaw": 0.0, "pitch": -1.55})
        )["ok"],
        json!(true)
    );
    let target_pos = handle(&mut a, &json!({"cmd": "agent.state"}))["egocentric"]["crosshair"]
        ["block_pos"]
        .as_array()
        .expect("甲向下看应命中脚下方块")
        .clone();
    let dig_cell = BlockPos::new(
        target_pos[0].as_i64().unwrap() as Coord,
        target_pos[1].as_i64().unwrap() as Coord,
        target_pos[2].as_i64().unwrap() as Coord,
    );
    let before_id = b.game.block(dig_cell);
    assert!(
        before_id.is_some_and(|id| id.0 != 0),
        "挖掘前应为实体方块：{before_id:?}"
    );
    assert_eq!(
        handle(
            &mut a,
            &json!({"cmd": "agent.act", "attack": true, "seconds": 2.0})
        )["ok"],
        json!(true)
    );
    wait_until(
        &mut a,
        &mut b,
        "方块破坏同步至乙端",
        Duration::from_secs(15),
        |_a, b| b.game.block(dig_cell).is_some_and(|id| id.0 == 0),
    );

    // 5. 断开重连：乙主动断开，甲看到乙离场；乙重连后再次互相可见且方块状态一致。
    let disc = handle(&mut b, &json!({"cmd": "agent.disconnect"}));
    assert_eq!(disc["ok"], json!(true), "{disc}");
    assert_eq!(disc["state"]["connection"]["state"], json!("disconnected"));
    wait_until(
        &mut a,
        &mut b,
        "甲观察到乙离场",
        Duration::from_secs(15),
        |a, _b| {
            let sa = handle(a, &json!({"cmd": "agent.state"}));
            peer_named(&sa, "bob").is_none()
        },
    );

    let rec = handle(&mut b, &json!({"cmd": "agent.reconnect"}));
    assert_eq!(rec["ok"], json!(true), "{rec}");
    wait_until(
        &mut a,
        &mut b,
        "乙重连后双方再次互见",
        Duration::from_secs(15),
        |a, b| {
            let sa = handle(a, &json!({"cmd": "agent.state"}));
            let sb = handle(b, &json!({"cmd": "agent.state"}));
            peer_named(&sa, "bob").is_some()
                && peer_named(&sb, "alice").is_some()
                && b.game.block(dig_cell).is_some_and(|id| id.0 == 0)
        },
    );

    assert_eq!(
        handle(&mut a, &json!({"cmd": "agent.quit"}))["ok"],
        json!(true)
    );
    assert_eq!(
        handle(&mut b, &json!({"cmd": "agent.quit"}))["ok"],
        json!(true)
    );
    drop(a);
    drop(b);
    let problems = host.close(None, None);
    assert!(problems.is_empty(), "关闭宿主异常：{problems:?}");
}
