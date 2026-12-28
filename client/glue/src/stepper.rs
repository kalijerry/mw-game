//! 逐拍推进的测试台架：进程内服务不起推进线程，世界走几拍由脚本说了算（#2834 #3351）。
//!
//! 两种推进分开：[`Stepper::frame`] 只走客户端一帧、收发消息，游戏时间不动；
//! [`Stepper::beats`] 让服务端走整数个固定步。机器、生长、下落这些规则只看拍数，
//! 所以同样的脚本得到同样的结果。会话在后台线程收发，回话什么时候到不固定，
//! 断言前用 [`Stepper::until`]、[`Stepper::settle`] 或查询等到它。

use crate::{CustomPacks, Headless};
use glam::DVec3;
use mw_items::{ItemRegistry, PlayerInv};
use mw_play::{FrameOutput, Mode, SpaceBlockCue, Survival, VoxelGame};
use mw_player::{FrameInput, Hit};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

mod ask;
mod hands;

/// 一帧的客户端时长，和服务端一拍一样长。
const DT: f32 = 0.05;
/// 等回话最多这么久；下一个是拍数用完后再等的时间（墙钟）。
const PATIENCE: Duration = Duration::from_secs(60);
const IN_FLIGHT: Duration = Duration::from_secs(2);

/// 一个接着进程内服务的无画面客户端。
pub struct Stepper {
    /// 客户端这一侧的游戏：方块、玩家和生命都从这里看。
    pub game: VoxelGame,
    /// 物品表。
    pub items: Arc<ItemRegistry>,
    /// 服务端发来的背包。
    pub inv: PlayerInv,
    /// 会话与服务。
    pub net: Headless,
    /// 客户端按什么模式处理输入。
    pub mode: Mode,
    /// 游戏在本机给出、要显示给玩家的提示，按先后。
    pub notices: Vec<String>,
    /// 载具和大环上挖放方块的声音提示，按先后。
    pub cues: Vec<SpaceBlockCue>,
    /// 最近一次右键打开的箱子，载具上的是口袋坐标。
    pub opened: Option<BlockPos>,
    /// 最近一帧准星指着的方块。
    pub target: Option<Hit>,
    /// 最近一帧的镜头位置。
    eye: DVec3,
    /// 出生点脚下地面上方的一格。
    origin: [Coord; 3],
}

impl Stepper {
    /// 打开 `dir` 里已经建好的世界（允许作弊指令），等出生点周围的区块到齐。
    pub fn open(dir: &Path, view: StreamConfig) -> Result<Self, String> {
        Self::open_with(&Models::default(), dir, view)
    }

    /// 同 [`Self::open`]，画面按 `models` 装配；要看机器造型的用。
    pub fn open_with(models: &Models, dir: &Path, view: StreamConfig) -> Result<Self, String> {
        Self::connect(models, dir, view, CustomPacks::default())?.arrive()
    }

    /// 同 [`Self::open`]，服务端和客户端另外装配 `custom` 里的玩法包。
    pub fn open_packs(dir: &Path, view: StreamConfig, custom: CustomPacks) -> Result<Self, String> {
        Self::connect(&Models::default(), dir, view, custom)?.arrive()
    }

    /// 等出生点周围到齐、人落脚。
    fn arrive(mut self) -> Result<Self, String> {
        self.until("区块到齐", |b| {
            (-2..=2).all(|dx| {
                (-2..=2).all(|dz| (-1..3).all(|dy| b.game.block(b.at(dx, dy, dz)).is_some()))
            })
        })?;
        self.land()?;
        Ok(self)
    }

    /// 同 [`Self::open`]，但人上次停在离出生点很远处（比如高空的大环上）：只等人落脚，
    /// 不等出生点周围。
    pub fn resume(dir: &Path, view: StreamConfig) -> Result<Self, String> {
        let mut bench = Self::connect(&Models::default(), dir, view, CustomPacks::default())?;
        bench.land()?;
        Ok(bench)
    }

    fn connect(
        models: &Models,
        dir: &Path,
        view: StreamConfig,
        custom: CustomPacks,
    ) -> Result<Self, String> {
        crate::fail_on_lost_ops();
        let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
        let floor = meta.spawn.ok_or("world has no spawn point")?;
        let (net, game) = Headless::open_packs(models, dir, view, true, custom)?;
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let bench = Self {
            game,
            items,
            inv,
            net,
            mode: Mode::Survival,
            notices: Vec::new(),
            cues: Vec::new(),
            opened: None,
            target: None,
            eye: DVec3::ZERO,
            origin: floor.map(|v| v as Coord),
        };
        Ok(bench)
    }

    /// 相对出生点的一格。
    pub fn at(&self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        let [x, y, z] = self.origin;
        BlockPos::new(x, y, z).offset([dx, dy, dz])
    }

    /// 客户端走一帧：收、处理输入、发。服务端不推进。
    pub fn frame(&mut self, input: FrameInput) {
        self.frame_out(input);
    }

    /// 同 [`Self::frame`]，交回这一帧的画面输出（音效、特效要看的）。
    pub fn frame_out(&mut self, input: FrameInput) -> FrameOutput {
        self.net.receive(&mut self.game, &self.items, &mut self.inv);
        let mut survival = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: self.mode,
        };
        let out = self.game.frame_with(&input, DT, &mut survival);
        self.eye = out.camera.eye;
        self.target = out.target;
        self.notices.extend(out.notices.iter().cloned());
        self.cues.extend(out.space_mining.iter().cloned());
        self.opened = out.chest.or(self.opened);
        self.net.send(&mut self.game, DT);
        std::thread::sleep(Duration::from_millis(2));
        out
    }

    /// 服务端走 `n` 拍，每拍前后客户端各照常走一帧。
    pub fn beats(&mut self, n: usize) -> Result<(), String> {
        for _ in 0..n {
            self.frame(FrameInput::default());
            self.net.tick()?;
        }
        Ok(())
    }

    /// 不推进世界，只走帧，等到 `done`。
    pub fn until(
        &mut self,
        what: &str,
        mut done: impl FnMut(&mut Self) -> bool,
    ) -> Result<(), String> {
        let deadline = Instant::now() + PATIENCE;
        while !done(self) {
            if let Some(reason) = &self.net.lost {
                return Err(format!("disconnected while waiting for {what}: {reason}"));
            }
            if Instant::now() >= deadline {
                return Err(format!("timed out waiting for {what}"));
            }
            self.frame(FrameInput::default());
        }
        Ok(())
    }

    /// 一拍一拍地走到 `done`，最多 `max` 拍。返回走了几拍。
    ///
    /// 拍数用完还会只走帧再等一小会儿。不要拿它断言耗时；要卡拍数用 [`Self::beats`] 加查询。
    pub fn beats_until(
        &mut self,
        what: &str,
        max: usize,
        mut done: impl FnMut(&mut Self) -> bool,
    ) -> Result<usize, String> {
        for spent in 0..=max {
            if done(self) {
                return Ok(spent);
            }
            self.beats(1)?;
        }
        // 回话和生物画面（按墙钟隔一阵拉一次）可能还在路上：不推进世界再等一会。
        let deadline = Instant::now() + IN_FLIGHT;
        while Instant::now() < deadline {
            self.frame(FrameInput::default());
            if done(self) {
                return Ok(max);
            }
        }
        Err(format!("{what}: not reached in {max} beats"))
    }

    /// 等在途命令和容器查询都有回话。
    pub fn settle(&mut self) -> Result<(), String> {
        self.until("replies", |b| {
            b.net.pending.is_empty() && b.net.chest_wait == 0
        })
    }

    /// 等人落脚：刚进场或被传送后人先停着，这时按什么都没用。
    fn land(&mut self) -> Result<(), String> {
        self.until("落脚", |b| b.game.remote_ready() && b.game.landed())
    }

    /// 发一行斜杠指令并等 `done`；指令换了位置的，再等人落脚。
    pub fn command(
        &mut self,
        line: String,
        done: impl FnMut(&mut Self) -> bool,
    ) -> Result<(), String> {
        let what = line.clone();
        self.net.server_command(line);
        self.until(&what, done)?;
        self.land()
    }

    /// 某个方块的编号。名字写错直接 panic。
    pub fn block_id(&self, name: &str) -> BlockId {
        self.game.registry().lookup(name).expect(name)
    }

    /// 把相对出生点的一格改成 `block`。
    pub fn set(&mut self, rel: [i32; 3], block: &str) -> Result<(), String> {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let id = self.block_id(block);
        if self.game.block(pos) == Some(id) {
            return Ok(());
        }
        let [x, y, z] = [pos.x, pos.y, pos.z];
        self.command(format!("/setblock {x} {y} {z} {block}"), |b| {
            b.game.block(pos) == Some(id)
        })
    }

    /// 脚边铺 5×5 的石头台面，上面三层清空。
    pub fn level(&mut self) -> Result<(), String> {
        for dx in -2..=2 {
            for dz in -2..=2 {
                for dy in 0..3 {
                    self.set([dx, dy, dz], "base:air")?;
                }
                self.set([dx, -1, dz], "base:stone")?;
            }
        }
        Ok(())
    }

    /// 换个地方玩：把人送到 `at` 并铺好台面，此后的相对坐标都从那里量起。要先切到创造模式。
    pub fn go(&mut self, at: [Coord; 3]) -> Result<(), String> {
        let [x, y, z] = at;
        self.origin = at;
        let (go, below) = (format!("/tp {x} {y} {z}"), self.at(0, -1, 0));
        // 第一次边掉边等落脚处载入，铺好再送一次。区块要服务端走着才载入。
        self.net.server_command(go.clone());
        self.beats_until("落脚处载入", 2_000, |b| b.game.block(below).is_some())?;
        self.set([0, -1, 0], "base:stone")?;
        self.command(go, |b| (b.game.player().body.pos.y - y as f64).abs() < 0.5)?;
        self.level()?;
        self.beats(20)
    }

    /// 背包（含副包）里某种物品的总数。
    pub fn count(&self, key: &str) -> u32 {
        let item = self.items.id(key).expect(key);
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let held = slots.flatten().filter(|s| s.item == item);
        held.map(|s| s.count).sum()
    }

    /// 要 `count` 个 `key` 并拿在手上。
    pub fn hold(&mut self, key: &str, count: u32) -> Result<(), String> {
        let item = self.items.id(key).expect(key);
        let want = self.count(key) + count;
        self.command(format!("/give {key} {count}"), |b| b.count(key) >= want)?;
        let slot = (0..9)
            .find(|&i| self.inv.inv.get(i).is_some_and(|s| s.item == item))
            .ok_or_else(|| format!("{key} is not on the hotbar"))?;
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.settle()
    }

    /// 存档后关掉服务和会话。重开用 [`Self::open`]。
    pub fn close(self, dir: &Path) -> Result<(), String> {
        self.net.save(dir)
    }
}
