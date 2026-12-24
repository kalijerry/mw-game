//! 在不同时刻强行结束进程：世界照样打开，操作靠日志补回来，不走放弃日志那条退路。
//!
//! 子进程是本测试程序自己。`KILL_ROUNDS` 可以加大轮数。
use mw_local_host::{HostConfig, Problem};
use mw_world::{ChunkPos, ChunkSource};
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

#[allow(dead_code)] // 台架里挖掘那些这里用不到。
mod yard;
use yard::{new_world, Yard};

const DIR: &str = "MW_KILLED_DIR";
const BLOCKS: [&str; 2] = ["base:stone", "base:dirt"];

/// 自动存档放得比被结束的时刻长，日志里总有要重放的记录。
fn config(dir: &Path) -> HostConfig {
    let mut cfg = HostConfig::new(dir);
    cfg.autosave = Duration::from_secs(4);
    cfg
}

/// 子进程：不停地要新区块（装载让地形修订往前走），同时改方块，直到被结束。
#[test]
fn child_keeps_playing() {
    let Ok(dir) = std::env::var(DIR) else {
        return;
    };
    let mut yard = Yard::open(config(Path::new(&dir)));
    let here = yard.at.chunk();
    let start = Instant::now();
    for step in 0.. {
        for n in 0..16 {
            let at = step * 16 + n;
            let pos = ChunkPos::new(here.x + at % 9 - 4, here.y, here.z + at / 9 % 9 - 4);
            yard.session.chunk_source().try_generate(pos);
        }
        yard.put(BLOCKS[step as usize % 2]);
        yard.pump();
        std::thread::sleep(Duration::from_millis(50));
        if step == 4 {
            std::fs::write(Path::new(&dir).join("playing"), "").unwrap();
        }
        assert!(start.elapsed() < Duration::from_secs(120), "没人来结束我");
    }
}

#[test]
fn the_world_reopens_after_being_killed_at_any_moment() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = new_world(tmp.path(), "a", 5);
    let rounds: u64 = std::env::var("KILL_ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4);
    for round in 0..rounds {
        let marker = dir.join("playing");
        let _ = std::fs::remove_file(&marker);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "child_keeps_playing", "--nocapture"])
            .env(DIR, &dir)
            .spawn()
            .unwrap();
        let start = Instant::now();
        while !marker.exists() {
            assert!(child.try_wait().unwrap().is_none(), "子进程自己退出了");
            assert!(start.elapsed() < Duration::from_secs(60), "子进程没开起来");
            std::thread::sleep(Duration::from_millis(10));
        }
        // 从刚开始玩到跨过一两次自动存档。
        std::thread::sleep(Duration::from_millis(round * 1777 % 9000));
        child.kill().unwrap();
        child.wait().unwrap();

        let mut yard = Yard::open(config(&dir));
        let lost: Vec<_> = yard.host.take_problems();
        assert!(
            !lost.iter().any(|p| matches!(p, Problem::Recovered(_))),
            "第 {round} 轮没能按日志恢复：{lost:?}"
        );
        yard.put("base:sand");
        let mut at = Instant::now();
        let mut log = Vec::new();
        while yard.block() != "base:sand" {
            for e in yard.pump() {
                if !matches!(e, mw_net::SessionEvent::ChunkUpdated { .. }) {
                    log.push(format!("{e:?}").chars().take(160).collect::<String>());
                }
            }
            if at.elapsed() > Duration::from_secs(3) {
                at = Instant::now();
                eprintln!("round {round} retry; saw {} {:#?}", yard.block(), log);
                log.clear();
                yard.put("base:sand");
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(yard.close(), []);
    }
}
