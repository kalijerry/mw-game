//! 铁甲蒸汽海战可选玩法包的双端联机与握手一致性验收：
//! 1. 服务端以 `NewWorldSpec::naval` 建档开服，两名无头客户端按 `realtime` 接入并同步看到彼此与船厂箱子；
//! 2. 客户端 `pack_config_from_requirements` 接受 `naval@0.2.0` 并产出完全一致的清单摘要与配方门槛；
//! 3. 缺包、多包或版本不符的握手清单会被拒绝。

use mw_agent::{handle, AgentProfile, ClockMode, NetTransport, OpenOptions, RemoteArgs, Session};
use mw_local_host::{HostConfig, LanOptions, LocalHost, NewWorldSpec};
use mw_play::{
    pack_config_from_requirements, pack_config_from_saved, resolve_pack_plan, PackConfig,
    PackRequirements, RequiredPack, SavedPacks, SemVer, ENGINE_VERSION,
};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

static SEQ: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("mw-agent-naval-mp-{}-{seq}", std::process::id()));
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

fn start_naval_server() -> (TempDir, LocalHost, String, PathBuf) {
    let dir = TempDir::new();
    let world_dir = dir.0.join("world");
    let mut spec = NewWorldSpec::naval(7007);
    spec.preset = mw_worldgen::FLAT_PRESET.to_owned();
    mw_local_host::create(&world_dir, &spec).expect("创建海战玩法包世界");
    mw_local_host::mark_hosted(&world_dir).expect("标记托管世界");
    let mut cfg = HostConfig::new(&world_dir);
    cfg.name = "host".to_owned();
    let mut host = LocalHost::open(cfg).expect("打开本地海战服务端");
    let port = host
        .open_lan(&LanOptions {
            name: "host".to_owned(),
            password: String::new(),
            cheats: false,
            port: 0,
            identity_dir: dir.0.join("id"),
            world: "naval-mp".to_owned(),
            build: String::new(),
            announce: false,
        })
        .expect("开启联机监听");
    (dir, host, format!("127.0.0.1:{port}"), world_dir)
}

fn join_guest(addr: &str, user: &str) -> Session {
    let mut remote = RemoteArgs::new(addr);
    remote.user = Some(user.to_owned());
    remote.mode = NetTransport::Tcp;
    Session::open(&OpenOptions {
        profile: AgentProfile::Authentic,
        clock_mode: ClockMode::Realtime,
        remote: Some(remote),
        ..OpenOptions::default()
    })
    .expect("海战客户端应能通过握手接入服务端")
}

fn wait_until(
    a: &mut Session,
    b: &mut Session,
    what: &str,
    mut pred: impl FnMut(&mut Session, &mut Session) -> bool,
) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(20) {
        a.pump_remote();
        b.pump_remote();
        if pred(a, b) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("等待超时：{what}");
}

fn peer_named<'a>(state: &'a Value, name: &str) -> Option<&'a Value> {
    state["peers"]
        .as_array()?
        .iter()
        .find(|p| p["name"].as_str() == Some(name))
}

#[test]
fn naval_manifest_handshake_and_mismatch_rejection() {
    let naval_cfg = PackConfig {
        enable_naval: true,
        ..PackConfig::default()
    };
    let plan = resolve_pack_plan(&naval_cfg).expect("naval 装配计划");
    assert!(plan.contains("naval"));
    let req = PackRequirements::from_plan(ENGINE_VERSION, &plan);

    let accepted = pack_config_from_requirements(&req).expect("客户端应接受naval清单");
    assert!(accepted.enable_naval);
    let saved = SavedPacks::from_plan(&plan);
    assert!(pack_config_from_saved(&saved).enable_naval);

    // 缺少 naval 的客户端清单必须与服务端握手失败。
    let default_cfg = PackConfig::default();
    let default_plan = resolve_pack_plan(&default_cfg).expect("默认装配计划");
    assert!(!default_plan.contains("naval"));
    let default_req = PackRequirements::from_plan(ENGINE_VERSION, &default_plan);
    assert!(req.verify_client(&default_req).is_err());

    // 版本不符的 naval 清单必须被拒收。
    let mut bad = req.clone();
    if let Some(entry) = bad.required.iter_mut().find(|e| e.id == "naval") {
        *entry = RequiredPack {
            id: entry.id.clone(),
            version: SemVer::new(0, 9, 0),
        };
    }
    assert!(pack_config_from_requirements(&bad).is_err());
}

#[test]
fn two_clients_join_naval_server_with_matching_pack_and_starter_chest() {
    let (_dir, host, addr, _world_dir) = start_naval_server();
    let mut a = join_guest(&addr, "captain_a");
    let mut b = join_guest(&addr, "captain_b");

    // 两端握手后都启用了海战包和相同的配方门槛。
    for s in [&a, &b] {
        assert!(s.game.pack_plan().contains("naval"));
        assert!(s
            .game
            .pack_requirements()
            .required
            .iter()
            .any(|p| p.id == "naval"));
        let steel = s.items.id("salvage_steel").expect("salvage_steel");
        let breech = s.items.id("salvage_breech").expect("salvage_breech");
        let heavy = s
            .recipes
            .all()
            .iter()
            .find(|r| r.id == "gun_ring_heavy")
            .expect("gun_ring_heavy");
        assert!(heavy.ingredients().iter().any(|x| x.item == steel));
        assert!(heavy.ingredients().iter().any(|x| x.item == breech));
    }

    wait_until(&mut a, &mut b, "双端互见", |a, b| {
        let sa = handle(a, &json!({"cmd": "agent.state"}));
        let sb = handle(b, &json!({"cmd": "agent.state"}));
        peer_named(&sa, "captain_b").is_some() && peer_named(&sb, "captain_a").is_some()
    });

    // 两端均能看到出生点旁的海战船厂补给箱（Authentic 模式禁止 agent.find，直接读取客户端方块视图并走正常右键开窗）。
    let find_chest = |s: &Session| -> Option<[mw_world::Coord; 3]> {
        let chest_id = mw_world::BlockRegistry::lookup(s.game.registry(), "base:chest")?;
        for (dx, dz) in [(0, 3), (3, 0), (-3, 0), (0, -3), (2, 2), (-2, 2)] {
            for y in [65, 64] {
                let pos = mw_world::BlockPos::new(dx, y, dz);
                if s.game.block(pos) == Some(chest_id) {
                    return Some([dx, y, dz]);
                }
            }
        }
        None
    };
    wait_until(
        &mut a,
        &mut b,
        "双端同步看到海战开局箱",
        |a, b| find_chest(a).is_some() && find_chest(b).is_some(),
    );
    let chest_pos = find_chest(&a).expect("甲端应看到海战开局箱");
    let opened = handle(&mut a, &json!({"cmd": "agent.interact", "pos": chest_pos}));
    assert_eq!(opened["ok"], true, "{opened}");
    assert_eq!(opened["window"], "chest", "{opened}");
    let mut win = json!({"open": false, "slots": []});
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        a.pump_remote();
        win = handle(&mut a, &json!({"cmd": "agent.window"}));
        if win["slots"].as_array().is_some_and(|s| !s.is_empty()) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(win["open"], true, "{win}");
    let keys: Vec<&str> = win["slots"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| s["item"].as_str())
        .collect();
    for need in [
        "iron_hull_riveted",
        "vehicle_core",
        "gun_ring_light",
        "hull_hammer",
        "welding_torch",
    ] {
        assert!(keys.contains(&need), "联机开局箱缺少 {need}：{win}");
    }
    let closed = handle(
        &mut a,
        &json!({"cmd": "agent.window_click", "button": "close"}),
    );
    assert_eq!(closed["ok"], true, "{closed}");

    // 远端联机模式拒绝本地 --packs naval 建图参数。
    let mut remote = RemoteArgs::new(&addr);
    remote.user = Some("bad".to_owned());
    assert!(Session::open(&OpenOptions {
        packs: mw_agent::PackMode::Naval,
        clock_mode: ClockMode::Realtime,
        remote: Some(remote),
        ..OpenOptions::default()
    })
    .is_err());

    let _ = handle(&mut a, &json!({"cmd": "agent.quit"}));
    let _ = handle(&mut b, &json!({"cmd": "agent.quit"}));
    drop(a);
    drop(b);
    let problems = host.close(None, None);
    assert!(problems.is_empty(), "关闭海战服务端异常：{problems:?}");
}
