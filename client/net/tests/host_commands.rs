//! 本地宿主里房主的指令：`/forceload`（#3342）和 C 键发的 `/gamemode`（#3345）。

use mw_items::{ItemRegistry, PlayerInv};
use mw_net_glue::Headless;
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use std::{path::Path, sync::Arc, time::Duration, time::Instant};

struct Host {
    net: Headless,
    game: VoxelGame,
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    }
}

impl Host {
    fn open(dir: &Path, cheats: bool) -> Self {
        let (net, game) = Headless::open(dir, cfg(), cheats).unwrap();
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut host = Self {
            net,
            game,
            items,
            inv,
        };
        host.until("放人进场", |h| h.game.remote_ready());
        host
    }

    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "等待超时：{what}");
            self.net.receive(&mut self.game, &self.items, &mut self.inv);
            self.net.send(&mut self.game, 0.05);
            self.net.tick().unwrap();
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    fn command(&mut self, line: &str) -> (bool, String) {
        self.net.replies.clear();
        self.net.server_command(line.to_owned());
        self.until(line, |h| !h.net.replies.is_empty());
        self.net.replies.remove(0)
    }
}

fn new_world(dir: &Path) {
    VoxelGame::open(Some(dir.to_owned()), 123, cfg())
        .unwrap()
        .save()
        .unwrap();
}

#[test]
fn the_host_keeps_chunks_loaded_across_a_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    new_world(&dir);
    let mut host = Host::open(&dir, true);
    let (ok, said) = host.command("/forceload add 40 4 40 0 1");
    assert!(ok, "{said}");
    let (ok, hit) = host.command("/forceload query 40 4 40");
    assert!(ok && hit.contains('#'), "{hit}");
    host.net.save(&dir).unwrap();
    drop(host);

    let mut host = Host::open(&dir, true);
    let (ok, list) = host.command("/forceload list");
    assert!(ok && list.contains("40"), "{list}");
    let (ok, said) = host.command("/forceload remove all");
    assert!(ok, "{said}");
    let (ok, miss) = host.command("/forceload query 40 4 40");
    assert!(ok && !miss.contains('#'), "{miss}");
}

#[test]
fn without_cheats_the_command_is_refused() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    new_world(&dir);
    let mut host = Host::open(&dir, false);
    let (ok, said) = host.command("/forceload add 40 4 40");
    assert!(!ok, "{said}");
}

// C 键在新版单机里发的就是这一行（#3345）。
#[test]
fn the_host_switches_mode_only_with_cheats() {
    for (cheats, allowed) in [(true, true), (false, false)] {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("world");
        new_world(&dir);
        let mut host = Host::open(&dir, cheats);
        let (ok, said) = host.command("/gamemode creative");
        assert_eq!(ok, allowed, "{said}");
    }
}

// 时间栏的“已停止”看的是这个标记（#3488）。
#[test]
fn stopping_the_daylight_shows_on_the_client() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    new_world(&dir);
    let mut host = Host::open(&dir, true);
    assert!(!host.game.time_frozen());
    let (ok, said) = host.command("/time freeze on");
    assert!(ok, "{said}");
    host.until("时间停住", |h| h.game.time_frozen());
    let (ok, said) = host.command("/time freeze off");
    assert!(ok, "{said}");
    host.until("时间继续", |h| !h.game.time_frozen());
}

// 地图上的路标来自服务端：指令加的和地图上点的都要回到客户端（#3472）。
#[test]
fn waypoints_reach_the_client() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    new_world(&dir);
    let mut host = Host::open(&dir, false);
    let has = |h: &Host, name: &str| {
        h.net
            .waypoints
            .as_ref()
            .is_some_and(|b| b.windows(name.len()).any(|w| w == name.as_bytes()))
    };
    // 刚进场时服务端还没收到位置，记脚下的路标会被拒。
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let (ok, said) = host.command("/waypoint add camp");
        if ok {
            break;
        }
        assert!(Instant::now() < deadline, "{said}");
        std::thread::sleep(Duration::from_millis(100));
        host.net.send(&mut host.game, 0.05);
        host.net.tick().unwrap();
    }
    host.until("指令加的路标", |h| has(h, "camp"));
    let (ok, said) = host.command("/waypoint at 7 70 -3 rock");
    assert!(ok, "{said}");
    host.until("点出来的路标", |h| has(h, "rock"));
}

// 房主 `/dim` 一个没有的维度会新建它，重开还在，不带名字时列出（#3531）。
#[test]
fn the_host_creates_a_dimension_that_survives_a_reopen() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("world");
    new_world(&dir);
    let mut host = Host::open(&dir, true);
    let (ok, said) = host.command("/dim quarry");
    assert!(ok, "{said}");
    host.until("落到新维度", |h| {
        h.game.active_dimension().as_str() == "base:quarry" && h.game.remote_ready()
    });
    host.net.save(&dir).unwrap();
    drop(host);

    let mut host = Host::open(&dir, true);
    let (ok, list) = host.command("/dim");
    assert!(ok && list.contains("base:quarry"), "{list}");
    let (ok, said) = host.command("/dim overworld");
    assert!(ok, "{said}");
    host.until("回主世界", |h| {
        h.game.active_dimension().as_str() == "base:overworld" && h.game.remote_ready()
    });
    let (ok, said) = host.command("/dim quarry");
    assert!(ok, "{said}");
}
