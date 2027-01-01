//! 出图和测速工具的临时世界：本进程里开服务端但不让它走拍，世界停在开局那一刻，
//! 画面这边走和联机一样的路径收区块。收发用 `mw_net_glue::Headless`。
//!
//! 静态布景可以直接改画面这边的方块（[`VoxelGame::set_block`]），服务端不知道；要服务端
//! 认得的布景走 [`ToolWorld::stage`]，要连拍会动的东西用 [`ToolWorld::live_frame`] 让世界走拍。传送、模式这类要服务端认可的事走 [`ToolWorld::command`]。

use crate::headless_host::TempDir;
use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_net_glue::{Headless, Scene};
use mw_play::{FrameOutput, RemoteCmd, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::mesh::ChunkMesh;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::Coord;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 等指令回话最多这么久（墙钟）。
const PATIENCE: Duration = Duration::from_secs(60);
/// 布景后至少收这么久：改动靠通知下发，到之前画面看着是闲着的。
const ARRIVAL: Duration = Duration::from_millis(1500);
/// 一段传送依次试的步长：落点要在服务端已经装好的范围里。
const STEPS: [f32; 6] = [32., 40., 48., 24., 16., 8.];
/// 服务端一拍的游戏秒数。
const BEAT: f32 = 0.05;
/// 横着挪时至少这么高，避开地形。
const CRUISE: f32 = 120.;

/// 一个停住的临时世界。字段按此顺序析构：先关服务端，再删目录。
pub(crate) struct ToolWorld {
    net: Headless,
    /// 普通世界基准沿用游戏上报完整区块清单的间隔。其余工具每帧上报。
    next_sync: Option<Instant>,
    pub(crate) game: VoxelGame,
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
    backlog: Backlog,
    /// [`ToolWorld::live_frame`] 攒下还没走的游戏秒数。
    owed: f32,
    /// 自己建的临时目录随世界一起删；调用方给的目录不归这里管。
    _dir: Option<TempDir>,
}

impl ToolWorld {
    /// 按种子建一个新世界并连上，房主允许用指令。
    pub(crate) fn create(models: &Models, seed: i64, view: StreamConfig) -> Result<Self, String> {
        let dir = TempDir::new();
        mw_local_host::create_world(&dir.0, seed).map_err(|e| format!("{e:#}"))?;
        Self::connect(models, &dir.0.clone(), Some(dir), view)
    }

    /// 打开 `source` 这个存档的副本，原存档不动。
    pub(crate) fn open_copy(
        models: &Models,
        source: &Path,
        view: StreamConfig,
    ) -> Result<Self, String> {
        let dir = TempDir::new();
        mw_play::bench::cache::copy_dir_recursive(source, &dir.0)?;
        Self::connect(models, &dir.0.clone(), Some(dir), view)
    }

    /// 就地打开 `dir` 里的世界。量读盘耗时的调用方用：它自己备份目录、清缓存。
    pub(crate) fn open_in(models: &Models, dir: &Path, view: StreamConfig) -> Result<Self, String> {
        Self::connect(models, dir, None, view)
    }

    fn connect(
        models: &Models,
        path: &Path,
        owned: Option<TempDir>,
        view: StreamConfig,
    ) -> Result<Self, String> {
        let (net, mut game) = Headless::open_with(models, path, view, true)?;
        game.bind_city_horizon(path);
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut world = Self {
            net,
            next_sync: None,
            game,
            items,
            inv,
            backlog: Backlog::default(),
            owed: 0.,
            _dir: owned,
        };
        world.wait("spawn", |w| w.game.remote_ready())?;
        Ok(world)
    }

    pub(crate) fn use_desktop_sync(&mut self) {
        self.next_sync = Some(Instant::now());
    }

    /// 走一帧：收服务端的东西，推进画面这边，再把自己的位置报回去。
    /// 返回的网格增量含等指令回话时攒下的部分，一个不少。
    pub(crate) fn frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        // 相机在哪由调用方定：服务端觉得走得太快发来的校正不能挪动它。
        let mut out = self.step(input, dt, true);
        self.backlog.absorb(&mut out);
        self.flush(&mut out);
        out
    }

    /// 把攒下的网格增量交给这一帧。
    fn flush(&mut self, out: &mut FrameOutput) {
        let held = std::mem::take(&mut self.backlog);
        out.removed = held.removed.into_values().collect();
        out.meshes = held.meshes.into_values().collect();
    }

    fn step(&mut self, input: &FrameInput, dt: f32, hold: bool) -> FrameOutput {
        let held = self.game.player().body.pos;
        self.net.receive(&mut self.game, &self.items, &mut self.inv);
        if hold && self.game.player().body.pos != held {
            self.game.player_mut().teleport(held);
        }
        let out = self.game.frame(input, dt);
        let sync = self
            .next_sync
            .as_mut()
            .is_none_or(|next| sync_due(next, Instant::now()));
        self.net.send_frame(&mut self.game, dt, sync);
        out
    }

    /// 让世界往前走的一帧：服务端按游戏时间每 50 毫秒走一拍，整帧不快于实际时间
    /// （服务端按墙钟判移动，画面这边按墙钟估大环转到哪了）。
    pub(crate) fn live_frame(
        &mut self,
        input: &FrameInput,
        dt: f32,
    ) -> Result<FrameOutput, String> {
        let started = Instant::now();
        // 这里要听服务端的：传送和校正照收，不像 [`Self::frame`] 把人钉在原地。
        let mut out = self.step(input, dt, false);
        self.backlog.absorb(&mut out);
        self.flush(&mut out);
        self.owed += dt;
        while self.owed >= BEAT {
            self.owed -= BEAT;
            self.net.tick()?;
        }
        std::thread::sleep(Duration::from_secs_f32(dt).saturating_sub(started.elapsed()));
        Ok(out)
    }

    /// 服务端对玩家说过的话，例如工程车队的开工和完工。
    pub(crate) fn told(&self) -> &[String] {
        &self.net.told
    }

    /// 像玩家那样发一条命令（上车、停车等），等服务端回话；被拒绝时报错。
    pub(crate) fn send(&mut self, cmd: RemoteCmd) -> Result<(), String> {
        let key = self.net.command(cmd).ok_or("命令发不出去")?;
        self.wait("command", |w| w.net.outcomes.contains_key(&key))?;
        match self.net.outcomes.remove(&key) {
            Some(done) => done.map(drop),
            None => Ok(()),
        }
    }

    /// 发一行斜杠指令，等服务端回话；被拒绝时报错。
    pub(crate) fn command(&mut self, line: &str) -> Result<(), String> {
        let seen = self.net.replies.len();
        self.net.server_command(line.to_owned());
        self.wait(line, |w| w.net.replies.len() > seen)?;
        match self.net.replies.last() {
            Some((false, why)) => Err(format!("{line}: {why}")),
            _ => Ok(()),
        }
    }

    /// 在服务端布景，再收一阵，让改动到画面这边。
    pub(crate) fn stage(
        &mut self,
        work: impl FnOnce(&mut Scene<'_>) + Send + 'static,
    ) -> Result<(), String> {
        self.net.stage(work)?;
        let until = Instant::now() + ARRIVAL;
        self.wait("stage", |_| Instant::now() >= until)
    }

    /// 在服务端把 `feet` 处站人的两格挖空，之后才传得进地下。
    pub(crate) fn carve(&mut self, feet: Vec3) -> Result<(), String> {
        let cell = mw_player::cell_at(feet.as_dvec3());
        for dy in 0..2 {
            let (x, y, z) = (cell.x, cell.y + dy, cell.z);
            self.command(&format!("/setblock {x} {y} {z} base:air"))?;
        }
        Ok(())
    }

    /// 让服务端把人挪到 `feet`。服务端只收已经装好、身体不卡在方块里的落点，
    /// 所以先升到地面以上，横着分段挪过去，再落到目标。
    pub(crate) fn travel(&mut self, feet: Vec3) -> Result<(), String> {
        let from = self.game.player().body.pos.as_vec3();
        let high = from.y.max(feet.y).max(CRUISE);
        let mut at = from;
        for stop in [from.with_y(high), feet.with_y(high), feet] {
            at = self.advance(at, stop)?;
        }
        Ok(())
    }

    /// 一段一段走到 `stop`。某个落点被拒（卡在方块里，或区块还没装）就换个步长再试。
    fn advance(&mut self, mut at: Vec3, stop: Vec3) -> Result<Vec3, String> {
        let deadline = Instant::now() + PATIENCE;
        while at != stop {
            let mut refused = String::new();
            for step in STEPS {
                let next = if at.distance(stop) <= step {
                    stop
                } else {
                    at + (stop - at).normalize() * step
                };
                match self.command(&format!("/tp {} {} {}", next.x, next.y, next.z)) {
                    Ok(()) => {
                        at = next;
                        refused.clear();
                        break;
                    }
                    Err(why) => refused = why,
                }
            }
            if !refused.is_empty() {
                if Instant::now() >= deadline {
                    return Err(refused);
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Ok(at)
    }

    /// 走零时长的帧直到 `done`。期间出的网格攒着，下一次 [`Self::frame`] 一并交出。
    pub(crate) fn wait(&mut self, what: &str, done: impl Fn(&Self) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            if let Some(reason) = &self.net.lost {
                return Err(format!("disconnected while waiting for {what}: {reason}"));
            }
            if Instant::now() >= deadline {
                return Err(format!("timed out waiting for {what}"));
            }
            let mut out = self.step(&FrameInput::default(), 0., false);
            self.backlog.absorb(&mut out);
            std::thread::sleep(Duration::from_millis(2));
        }
        Ok(())
    }
}

/// 还没交给画面的网格增量。同一区块只留最后的结果。
#[derive(Default)]
struct Backlog {
    meshes: BTreeMap<[i64; 3], ChunkMesh>,
    removed: BTreeMap<[i64; 3], [Coord; 3]>,
}

impl Backlog {
    fn absorb(&mut self, out: &mut FrameOutput) {
        for key in out.removed.drain(..) {
            let wide = key.map(i64::from);
            self.meshes.remove(&wide);
            self.removed.insert(wide, key);
        }
        for mesh in out.meshes.drain(..) {
            let wide = mesh.key.map(i64::from);
            self.removed.remove(&wide);
            self.meshes.insert(wide, mesh);
        }
    }
}

fn sync_due(next: &mut Instant, now: Instant) -> bool {
    if now < *next {
        return false;
    }
    *next = now + crate::voxel_app::LOADED_SYNC_INTERVAL;
    true
}

#[test]
fn loaded_list_is_immediate_then_paced_without_catch_up() {
    let t = Instant::now();
    let mut next = t;
    assert!(sync_due(&mut next, t));
    assert!(!sync_due(&mut next, t + Duration::from_millis(249)));
    assert!(sync_due(&mut next, t + Duration::from_millis(250)));
    assert!(sync_due(&mut next, t + Duration::from_secs(3)));
    assert!(!sync_due(&mut next, t + Duration::from_secs(3)));
}
