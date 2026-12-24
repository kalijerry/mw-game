//! 双无头客户端联机集成测试：接入本地加密监听，验证 `realtime` 时钟约束、
//! 禁止 `think_pause`、位置与朝向同步、方块破坏同步及断开重连一致性。

use mw_agent::{handle, AgentProfile, ClockMode, NetTransport, OpenOptions, RemoteArgs, Session};
use mw_local_host::{HostConfig, LanOptions, LocalHost, NewWorldSpec};
use mw_world::{BlockPos, Coord};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new(prefix: &str) -> Self {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("{prefix}-{}-{seq}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn start_lan_host() -> (TempDir, LocalHost, String) {
    let dir = TempDir::new("mw-agent-lan");
    let world_dir = dir.0.join("world");
    let mut spec = NewWorldSpec::new(5120);
    spec.preset = mw_worldgen::FLAT_PRESET.to_owned();
    mw_local_host::create(&world_dir, &spec).expect("创建超平坦联机世界");
    mw_local_host::mark_hosted(&world_dir).expect("标记为托管世界");
    let mut cfg = HostConfig::new(&world_dir);
    cfg.name = "host".to_owned();
    let mut host = LocalHost::open(cfg).expect("打开本地宿主");
    let port = host
        .open_lan(&LanOptions {
            name: "host".to_owned(),
            password: String::new(),
            cheats: false,
            port: 0,
            identity_dir: dir.0.join("id"),
            world: "agent-test".to_owned(),
            build: String::new(),
            announce: false,
        })
        .expect("开启本地加密联机监听");
    (dir, host, format!("127.0.0.1:{port}"))
}

fn open_guest(addr: &str, user: &str, profile: AgentProfile) -> Session {
    let mut remote = RemoteArgs::new(addr);
    remote.user = Some(user.to_owned());
    remote.mode = NetTransport::Tcp;
    Session::open(&OpenOptions {
        profile,
        clock_mode: ClockMode::Realtime,
        remote: Some(remote),
        ..OpenOptions::default()
    })
    .expect("无头代理应能接入本地联机服")
}

fn wait_until(
    a: &mut Session,
    b: &mut Session,
    what: &str,
    timeout: Duration,
    mut pred: impl FnMut(&mut Session, &mut Session) -> bool,
) {
    let start = Instant::now();
    while start.elapsed() < timeout {
        a.pump_remote();
        b.pump_remote();
        if pred(a, b) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let sa = handle(a, &json!({"cmd": "agent.state"}));
    let sb = handle(b, &json!({"cmd": "agent.state"}));
    panic!("等待超时：{what}\na={sa}\nb={sb}");
}

fn peer_named<'a>(state: &'a Value, name: &str) -> Option<&'a Value> {
    state["peers"]
        .as_array()?
        .iter()
        .find(|p| p["name"].as_str() == Some(name))
}

#[test]
fn remote_rejects_think_pause_and_local_only_ops() {
    let (_dir, host, addr) = start_lan_host();
    let mut remote = RemoteArgs::new(&addr);
    remote.user = Some("alice".to_owned());
    let err = Session::open(&OpenOptions {
        profile: AgentProfile::Authentic,
        clock_mode: ClockMode::ThinkPause,
        remote: Some(remote),
        ..OpenOptions::default()
    })
    .err()
    .expect("联机模式必须拒绝 think_pause 时钟");
    assert!(
        err.contains("realtime") && err.contains("think_pause"),
        "{err}"
    );

    let mut a = open_guest(&addr, "alice", AgentProfile::Authentic);
    assert!(a.is_remote());
    assert_eq!(a.clock_mode(), ClockMode::Realtime);
    let tp = handle(&mut a, &json!({"cmd": "agent.think_pause", "paused": true}));
    assert_eq!(tp["ok"], json!(false), "{tp}");
    assert!(
        tp["error"]
            .as_str()
            .is_some_and(|e| e.contains("realtime") && e.contains("think_pause")),
        "{tp}"
    );
    assert_eq!(
        handle(&mut a, &json!({"cmd": "agent.save"}))["ok"],
        json!(false)
    );
    assert_eq!(
        handle(&mut a, &json!({"cmd": "agent.world", "flat": true}))["ok"],
        json!(false)
    );
    drop(a);
    let problems = host.close(None, None);
    assert!(problems.is_empty(), "关闭宿主异常：{problems:?}");
}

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
