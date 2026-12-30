//! 本地宿主的验收：退出后马上重开内容一致，暂停不走也不掉线，连挖不断线，
//! 强行结束后最多丢一个自动存档间隔。
use mw_local_host::{is_hosted, load_cheats, save_cheats, Backup, HostConfig, LocalHost};
use std::path::Path;
use std::time::{Duration, Instant};

mod yard;
use yard::{new_world, state, Yard};

/// 验收要跑满时长时用环境变量放长，平时用短的。
fn secs(var: &str, short: u64) -> Duration {
    let long = std::env::var(var).ok().and_then(|v| v.parse().ok());
    Duration::from_secs(long.unwrap_or(short))
}

#[test]
fn reopening_right_after_leaving_finds_the_same_world() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    assert!(is_hosted(&dir));
    for block in ["base:stone", "base:dirt"] {
        let mut yard = Yard::open(HostConfig::new(&dir));
        assert!(
            LocalHost::open(HostConfig::new(&dir)).is_err(),
            "同一存档开了两次"
        );
        yard.put(block);
        yard.see(block);
        assert_eq!(yard.close(), []);

        let mut again = Yard::open(HostConfig::new(&dir));
        again.see(block);
        let backup = Backup { stamp: 1, keep: 2 };
        let Yard { host, session, .. } = again;
        let backup = (block == "base:dirt").then_some(backup);
        assert_eq!(host.close(Some(session), backup), []);
    }
    assert!(dir.join("backups/b.1/world.txt").exists());
    // 换一个世界接着开，前一个不会留下东西。
    let other = new_world(tmp.path(), "b", 6);
    assert_eq!(Yard::open(HostConfig::new(other)).close(), []);
}

#[test]
fn the_last_edit_before_leaving_is_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let yard = Yard::open(HostConfig::new(&dir));
    // 放下就按暂停、退出，不等回音。
    yard.put("base:stone");
    yard.host.set_paused(&yard.session, true);
    assert_eq!(yard.close(), []);
    let mut again = Yard::open(HostConfig::new(&dir));
    again.see("base:stone");
    assert_eq!(again.close(), []);
}

#[test]
fn turning_cheats_off_blocks_commands_and_is_remembered() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig::new(&dir));
    yard.put("base:stone");
    yard.see("base:stone");
    // 运行中的开关独立于磁盘上的值。
    save_cheats(&dir, false).unwrap();
    assert!(yard.host.world_cheats_enabled());
    save_cheats(&dir, true).unwrap();
    yard.session.send_server_command("/cheats off");
    yard.until("关掉作弊", |_, _| !load_cheats(&dir));
    assert!(!yard.host.world_cheats_enabled());
    // 退出会把操作发完，重开后要是还能放，看到的就是泥土。
    yard.put("base:dirt");
    assert_eq!(yard.close(), []);
    assert!(!load_cheats(&dir));

    let mut again = Yard::open(HostConfig::new(&dir));
    again.see("base:stone");
    again.put("base:dirt");
    again.session.send_server_command("/cheats on");
    again.until("打开作弊", |_, _| load_cheats(&dir));
    assert!(again.host.world_cheats_enabled());
    assert_eq!(again.block(), "base:stone", "关着作弊还能放方块");
    again.put("base:dirt");
    again.see("base:dirt");
    assert_eq!(again.close(), []);
}

#[test]
fn a_world_in_the_old_layout_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("world.txt"), "format 1\n").unwrap();
    let refused = LocalHost::open(HostConfig::new(tmp.path())).err().unwrap();
    assert!(refused.contains("old save layout"), "{refused}");
}

#[test]
fn dropping_the_host_still_saves() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig::new(&dir));
    yard.put("base:stone");
    yard.see("base:stone");
    drop(yard);
    let mut again = Yard::open(HostConfig::new(&dir));
    again.see("base:stone");
    assert_eq!(again.close(), []);
}

/// 默认停 5 秒，已经超过 3.5 秒的在场租约；`HOST_PAUSE=300` 停五分钟。
#[test]
fn a_pause_stops_the_world_and_keeps_the_player() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig::new(&dir));
    yard.put("base:stone");
    yard.see("base:stone");
    yard.host.set_paused(&yard.session, true);
    // 正在做的那一拍做完。
    std::thread::sleep(Duration::from_millis(500));
    yard.host.save().unwrap();
    let before = state(&dir, "runtime-meta").unwrap();
    yard.put("base:dirt");
    let until = Instant::now() + secs("HOST_PAUSE", 5);
    while Instant::now() < until {
        yard.pump();
        assert_eq!(yard.block(), "base:stone", "暂停时还在执行命令");
        std::thread::sleep(Duration::from_millis(20));
    }
    yard.host.save().unwrap();
    assert_eq!(
        state(&dir, "runtime-meta").unwrap(),
        before,
        "暂停时世界还在走"
    );
    yard.host.set_paused(&yard.session, false);
    yard.see("base:dirt");
    // 再走一阵，租约要是算进了暂停的时间，这时会把人请出去。
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        yard.pump();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(yard.upsets, []);
    assert_eq!(yard.close(), []);
    assert_ne!(state(&dir, "runtime-meta").unwrap(), before);
}

/// 创造模式连挖每 0.15 秒一次。默认 12 秒，已经远超五秒三十条；`HOST_DIG=60` 挖一分钟。
#[test]
fn digging_without_a_break_never_drops_the_session() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut yard = Yard::open(HostConfig {
        autosave: Duration::from_secs(1),
        ..HostConfig::new(&dir)
    });
    let until = Instant::now() + secs("HOST_DIG", 12);
    while Instant::now() < until {
        yard.put("base:dirt");
        yard.dig();
        yard.pump();
        std::thread::sleep(Duration::from_millis(150));
    }
    while yard.unanswered() > 0 {
        yard.until("全部回音", |y, _| y.unanswered() == 0);
    }
    assert_eq!(yard.upsets, []);
    assert_eq!(yard.host.take_problems(), []);
    assert_eq!(yard.close(), []);
}

const VICTIM: &str = "HOST_VICTIM";

/// 被下面的测试当子进程跑：放一块石头，等着被强行结束。
#[test]
#[ignore = "只作子进程用"]
fn victim() {
    let Some(dir) = std::env::var_os(VICTIM) else {
        return;
    };
    let mut yard = Yard::open(HostConfig {
        autosave: Duration::from_secs(1),
        ..HostConfig::new(Path::new(&dir))
    });
    yard.put("base:stone");
    yard.see("base:stone");
    std::fs::write(Path::new(&dir).with_extension("ready"), "").unwrap();
    loop {
        yard.pump();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_killed_process_loses_at_most_one_autosave_interval() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let generation = |dir: &Path| {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        names.sort();
        names
    };
    let before = generation(&dir);
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "victim", "--ignored"])
        .env(VICTIM, &dir)
        .spawn()
        .unwrap();
    let start = Instant::now();
    while !dir.with_extension("ready").exists() {
        assert!(start.elapsed() < Duration::from_secs(60), "子进程没进世界");
        std::thread::sleep(Duration::from_millis(20));
    }
    // 一个间隔加写盘的时间。
    std::thread::sleep(Duration::from_millis(2500));
    child.kill().unwrap();
    child.wait().unwrap();
    assert_ne!(generation(&dir), before, "没有自动存档");
    let clock = state(&dir, "runtime-meta").unwrap();
    assert!(!clock.is_empty());
    let mut again = Yard::open(HostConfig::new(&dir));
    again.see("base:stone");
    assert_eq!(again.close(), []);
}

#[test]
fn a_pack_the_save_remembers_but_cannot_load_is_reported_as_dormant() {
    use mw_save::ChunkStore;
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let key = mw_runtime::SAVED_PACKS_RECORD_KEY;
    let mut store = mw_save::DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
    store
        .update_meta(|m| {
            let history = m.records.entry(key.into()).or_default();
            let comma = if history.is_empty() { "" } else { "," };
            history.push_str(&format!("{comma}other@0.1.0"));
        })
        .unwrap();
    store.flush().unwrap();
    drop(store);
    let yard = Yard::open(HostConfig::new(&dir));
    assert_eq!(yard.host.dormant_packs(), ["other"]);
    assert_eq!(yard.close(), []);
}

// 新版单机的网页控制台开在服务端里（#3472）。
#[test]
fn the_web_console_is_served_on_loopback() {
    use std::io::{Read, Write};
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let mut config = HostConfig::new(&dir);
    config.web_port = Some(0);
    let host = LocalHost::open(config).unwrap();
    let addr = host.web_addr().expect("网页控制台没开");
    assert!(addr.ip().is_loopback());
    let mut page = std::net::TcpStream::connect(addr).unwrap();
    page.write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut head = [0; 12];
    page.read_exact(&mut head).unwrap();
    assert_eq!(&head, b"HTTP/1.1 200");
    assert_eq!(host.close(None, None), []);
}

/// 只编了一部分玩法包的客户端：世界要用名单外的包就打不开，只装名单里的新世界照常进。
#[test]
fn only_the_callers_packs_are_mounted() {
    let tmp = tempfile::tempdir().unwrap();
    let limited = |dir: &Path| HostConfig {
        packs: Some(vec!["waypoints".into()]),
        ..HostConfig::new(dir)
    };
    let full = new_world(tmp.path(), "full", 5);
    let refused = LocalHost::open(limited(&full)).err().expect("不该打得开");
    assert!(refused.contains("本版本没有的玩法包"), "{refused}");

    let bare = tmp.path().join("bare");
    let spec = mw_local_host::NewWorldSpec {
        packs: Some(vec!["waypoints".into()]),
        ..mw_local_host::NewWorldSpec::new(5)
    };
    mw_local_host::create(&bare, &spec).unwrap();
    let host = LocalHost::open(limited(&bare)).unwrap();
    let mounted: Vec<String> = host
        .requirements()
        .required
        .iter()
        .map(|e| e.id.clone())
        .collect();
    assert_eq!(mounted, ["waypoints"]);
    assert_eq!(host.close(None, None), []);
}
