//! 加载与探索基准用的本地服务：建世界、开世界，服务端另起线程按固定节拍走。

mod flight;

pub use flight::FlightWorld;

use crate::Headless;
use mw_items::{ItemRegistry, PlayerInv};
use mw_play::bench::{BenchHost, BenchWorld};
use mw_play::{FrameOutput, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// 服务端一拍的间隔，和游戏里一致。
const TICK: Duration = Duration::from_millis(50);

/// 进程内的本地服务。
pub struct Hosted;

impl BenchHost for Hosted {
    fn create(&self, dir: &Path, seed: i64) -> Result<(), String> {
        mw_network::authority::create_world(dir, seed)
            .map(|_| ())
            .map_err(|e| format!("{e:#}"))
    }

    fn open(&self, dir: &Path, view: StreamConfig) -> Result<Box<dyn BenchWorld>, String> {
        Ok(Box::new(open_world(dir, view)?))
    }
}

fn open_world(dir: &Path, view: StreamConfig) -> Result<World, String> {
    let (net, game) = Headless::open(dir, view, true)?;
    let items = game.shared_catalog().0;
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let stop = Arc::new(AtomicBool::new(false));
    let (auth, stopping) = (net.auth.clone(), stop.clone());
    let ticker = std::thread::spawn(move || {
        // 推进失败时不再走；画面这边随后会超时报错。
        while !stopping.load(Ordering::Relaxed) && auth.tick().is_ok() {
            std::thread::sleep(TICK);
        }
    });
    Ok(World {
        net,
        game,
        items,
        inv,
        stop,
        ticker: Some(ticker),
        dir: dir.to_path_buf(),
        creative: false,
    })
}

struct World {
    net: Headless,
    game: VoxelGame,
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
    stop: Arc<AtomicBool>,
    ticker: Option<JoinHandle<()>>,
    dir: PathBuf,
    creative: bool,
}

impl BenchWorld for World {
    fn game(&mut self) -> &mut VoxelGame {
        &mut self.game
    }

    fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.net.receive(&mut self.game, &self.items, &mut self.inv);
        // 探针直接放拆方块：要创造模式服务端才认。进场后发一次，不等回话。
        if !self.creative && self.game.remote_ready() {
            self.creative = true;
            self.net.server_command("/gamemode creative".into());
        }
        let out = self.game.frame(input, dt);
        self.net.send(&mut self.game, dt);
        out
    }

    fn place(&mut self) -> Result<(BlockPos, BlockId), String> {
        const NAME: &str = "base:stone";
        let id = self.game.registry().lookup(NAME).ok_or(NAME)?;
        let pos = self.free_cell().ok_or("身边没有能放方块的空格")?;
        let line = format!("/setblock {} {} {} {NAME}", pos.x, pos.y, pos.z);
        let seen = self.net.replies.len();
        self.net.server_command(line);
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.net.replies.len() == seen || self.game.block(pos) != Some(id) {
            if let Some((false, why)) = self.net.replies.get(seen) {
                return Err(why.clone());
            }
            if Instant::now() >= deadline {
                return Err("放置的方块迟迟没有下发".to_string());
            }
            self.frame(&FrameInput::default(), 0.);
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok((pos, id))
    }

    fn save(&mut self) -> Result<(), String> {
        self.net.save(&self.dir)
    }
}

impl World {
    /// 脚边两三格内、下面有东西的第一个空格。
    fn free_cell(&self) -> Option<BlockPos> {
        let feet = self.game.player().body.pos;
        let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as Coord);
        [2, -2, 3, -3]
            .into_iter()
            .flat_map(|dx| [0, 1, 2, -1].map(|dy| BlockPos::new(x + dx, y + dy, z)))
            .find(|&p| {
                let below = BlockPos::new(p.x, p.y - 1, p.z);
                self.game.block(p) == Some(AIR) && self.game.block(below).is_some_and(|b| b != AIR)
            })
    }
}

impl Drop for World {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.ticker.take() {
            let _ = t.join();
        }
    }
}

#[test]
fn short_explore_run_keeps_zero_defects() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        max_generating: 8,
        lod: Vec::new(),
        ..StreamConfig::default()
    };
    let limit = Duration::from_secs(60);
    let sample = mw_play::bench::run_explore(&Hosted, 2026, &cfg, 1, false, limit).unwrap();
    assert_eq!(sample.steps, 60);
    assert_eq!(
        sample.clip_through_events, 0,
        "{:?}",
        sample.first_clip_detail
    );
    assert_eq!(
        sample.rollback_count, 0,
        "{:?}",
        sample.first_rollback_detail
    );
}
