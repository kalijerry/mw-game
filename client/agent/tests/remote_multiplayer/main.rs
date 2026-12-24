//! 双无头客户端联机集成测试：接入本地加密监听，验证 `realtime` 时钟约束、
//! 禁止 `think_pause`、位置与朝向同步、方块破坏同步及断开重连一致性。

use mw_agent::{handle, AgentProfile, ClockMode, NetTransport, OpenOptions, RemoteArgs, Session};
use mw_local_host::{HostConfig, LanOptions, LocalHost, NewWorldSpec};
use mw_world::{BlockPos, Coord};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
mod two_authentic_agents_sync_pose_block_edit_and_reconnect_ops;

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
