//! `authentic` 模式门禁、本地宿主关作弊开关、墙钟节拍与确定性旁路回放集成测试。

use mw_agent::profile::AUTHENTIC_DENIED_COMMANDS;
use mw_agent::replay::{digest_jsonl, ReplayFrame, DT_MS};
use mw_agent::{
    handle, tool_schemas_for, AgentProfile, EgocentricState, OpenOptions, Session,
    HOST_FRAME_INTERVAL,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::time::{Duration, Instant};

fn open_profile(profile: AgentProfile, replay_out: Option<PathBuf>) -> Session {
    Session::open(&OpenOptions {
        seed: Some(11),
        trial: None,
        creative: false,
        dir: None,
        flat: true,
        profile,
        replay_out,
        ..OpenOptions::default()
    })
    .expect("应能打开本地权威宿主世界")
}

#[test]
fn authentic_disables_host_cheats_and_dev_enables_them() {
    let auth = open_profile(AgentProfile::Authentic, None);
    assert_eq!(auth.profile(), AgentProfile::Authentic);
    assert!(!auth.host_cheats());

    let dev = open_profile(AgentProfile::Dev, None);
    assert_eq!(dev.profile(), AgentProfile::Dev);
    assert!(dev.host_cheats());

    assert_eq!(OpenOptions::default().profile, AgentProfile::Dev);
    let creative_err = Session::open(&OpenOptions {
        profile: AgentProfile::Authentic,
        creative: true,
        flat: true,
        ..OpenOptions::default()
    });
    assert!(creative_err.is_err(), "authentic 下应拒绝 --creative");
}

#[test]
fn authentic_hides_and_rejects_bypass_and_omniscient_commands() {
    let schemas = tool_schemas_for(AgentProfile::Authentic);
    let names: Vec<&str> = schemas
        .as_array()
        .expect("tool_schemas_for 应返回数组")
        .iter()
        .filter_map(|t| t.get("name").and_then(Value::as_str))
        .collect();
    for forbidden in AUTHENTIC_DENIED_COMMANDS {
        assert!(
            !names.contains(&forbidden),
            "authentic schema 不应暴露 {forbidden}"
        );
    }
    let look_schema = schemas
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "agent.look")
        .expect("authentic 应保留 agent.look");
    assert!(
        look_schema.pointer("/inputSchema/properties/at").is_none(),
        "authentic 的 agent.look schema 不应暴露 at"
    );

    let mut s = open_profile(AgentProfile::Authentic, None);
    for forbidden in AUTHENTIC_DENIED_COMMANDS {
        let req = match forbidden {
            "agent.command" => json!({"cmd": forbidden, "text": "/give dirt 64"}),
            "agent.set_blocks" => {
                json!({"cmd": forbidden, "blocks": [{"pos": [0, 0, 0], "block": "stone"}]})
            }
            "agent.spawn_actor" => json!({"cmd": forbidden, "kind": "base:wanderer"}),
            "agent.blocks" => json!({"cmd": forbidden, "center": [0, 0, 0], "radius": 1}),
            "agent.find" => json!({"cmd": forbidden, "block": "stone"}),
            "agent.goto" => json!({"cmd": forbidden, "pos": [1, 1, 1]}),
            "agent.action" => json!({"cmd": forbidden, "type": "inv", "kind": 0, "slot": 0}),
            _ => json!({"cmd": forbidden}),
        };
        let r = handle(&mut s, &req);
        assert_eq!(r["ok"], json!(false), "authentic 必须拒绝 {forbidden}：{r}");
    }

    let look_at = handle(&mut s, &json!({"cmd": "agent.look", "at": [0.0, 1.0, 2.0]}));
    assert_eq!(
        look_at["ok"],
        json!(false),
        "authentic 必须拒绝 look(at)：{look_at}"
    );

    let look_angles = handle(
        &mut s,
        &json!({"cmd": "agent.look", "yaw": 0.3, "pitch": -0.2}),
    );
    assert_eq!(
        look_angles["ok"],
        json!(true),
        "authentic 应允许 yaw/pitch：{look_angles}"
    );
    assert_authentic_state_has_no_leaks(&look_angles);

    let world_creative = handle(
        &mut s,
        &json!({"cmd": "agent.world", "creative": true, "flat": true}),
    );
    assert_eq!(
        world_creative["ok"],
        json!(false),
        "authentic 应拒绝切到创造模式"
    );

    let waited = handle(&mut s, &json!({"cmd": "agent.wait", "seconds": 0.05}));
    assert_eq!(waited["ok"], json!(true));
    assert_authentic_state_has_no_leaks(&waited["state"]);

    let st = handle(&mut s, &json!({"cmd": "agent.state"}));
    assert_eq!(st["ok"], json!(true));
    assert_authentic_state_has_no_leaks(&st);
    let ego: EgocentricState =
        serde_json::from_value(st["egocentric"].clone()).expect("应附带合法的 EgocentricState");
    assert_eq!(ego.sim_tick, 1);
    assert!(ego.pointer_locked);
}

fn assert_authentic_state_has_no_leaks(v: &Value) {
    assert!(v.get("egocentric").is_some(), "应包含 egocentric：{v}");
    let hud = v.get("mainline_hud").expect("应包含只读 mainline_hud");
    assert!(
        hud.get("victory").is_some(),
        "mainline_hud 应含 victory：{hud}"
    );
    assert!(hud.get("act").is_some(), "mainline_hud 应含 act：{hud}");
    for leaked in ["player", "target", "target_actor"] {
        assert!(
            v.get(leaked).is_none(),
            "authentic 不应泄露原始 {leaked}：{v}"
        );
    }
}

#[test]
fn host_frame_interval_paces_active_steps_and_pauses_between_calls() {
    assert_eq!(HOST_FRAME_INTERVAL, Duration::from_millis(16));
    let mut s = open_profile(AgentProfile::Authentic, None);

    let t0 = s.clock_ms();
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(s.clock_ms(), t0, "思考暂停间隙世界时间必须保持停住");

    let start = Instant::now();
    let r = handle(&mut s, &json!({"cmd": "agent.wait", "seconds": 0.25}));
    let elapsed = start.elapsed();
    assert_eq!(r["ok"], json!(true));
    assert_eq!(r["steps"], 5);
    assert_eq!(s.clock_ms(), t0 + 5 * DT_MS);
    assert!(
        elapsed >= Duration::from_millis(55),
        "5 个活动拍应受 FRAME=16ms 墙钟节拍约束（实际 {elapsed:?}）"
    );
}

#[test]
fn replay_out_produces_identical_jsonl_and_digest() {
    let base = std::env::temp_dir().join(format!("mw-agent-replay-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let p1 = base.join("run1.jsonl");
    let p2 = base.join("run2.jsonl");
    let script = [
        json!({"cmd": "agent.state"}),
        json!({"cmd": "agent.wait", "seconds": 0.2}),
        json!({"cmd": "agent.look", "yaw": 0.4, "pitch": -0.15}),
        json!({"cmd": "agent.act", "forward": true, "seconds": 0.2}),
        json!({"cmd": "agent.inventory"}),
    ];

    let run = |path: &PathBuf| {
        let mut s = open_profile(AgentProfile::Authentic, Some(path.clone()));
        for req in &script {
            let r = handle(&mut s, req);
            assert_eq!(r["ok"], json!(true), "脚本请求 {req} 失败：{r}");
        }
        let d = s.replay_digest().expect("应存在回放摘要");
        drop(s);
        let text = std::fs::read_to_string(path).expect("应写出 JSONL 回放文件");
        (d, text)
    };

    let (d1, text1) = run(&p1);
    let (d2, text2) = run(&p2);
    let _ = std::fs::remove_dir_all(&base);

    assert_eq!(d1, d2, "两次同输入回放摘要必须完全一致");
    assert_eq!(text1, text2, "两次同输入回放 JSONL 内容必须完全一致");
    assert_eq!(format!("{:016x}", digest_jsonl(&text1)), d1);

    let frames: Vec<ReplayFrame> = text1
        .lines()
        .map(|l| serde_json::from_str(l).expect("每行应为合法 ReplayFrame"))
        .collect();
    assert_eq!(frames.len(), script.len());
    assert_eq!(frames[1].elapsed_ms, 200);
    assert_eq!(frames[1].sim_tick, 4);
    assert_eq!(frames[3].elapsed_ms, 400);
    assert_eq!(frames[3].sim_tick, 8);
}
