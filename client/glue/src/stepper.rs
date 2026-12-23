//! 逐拍推进的测试台架：进程内服务不起推进线程，世界走几拍由脚本说了算（#2834 #3351）。
//!
//! 两种推进分开：[`Stepper::frame`] 只走客户端一帧、收发消息，游戏时间不动；
//! [`Stepper::beats`] 让服务端走整数个固定步。机器、生长、下落这些规则只看拍数，
//! 所以同样的脚本得到同样的结果。会话在后台线程收发，回话什么时候到不固定，
//! 断言前用 [`Stepper::until`]、[`Stepper::settle`] 或查询等到它。

use crate::Headless;
use glam::{Vec2, Vec3};
use mw_items::{ItemRegistry, PlayerInv};
use mw_play::{Mode, SpaceBlockCue, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::{
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

mod ask;

/// 一帧的客户端时长，和服务端一拍一样长。
const DT: f32 = 0.05;
/// 等回话最多这么久（墙钟）。
const PATIENCE: Duration = Duration::from_secs(60);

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
    /// 最近一帧的镜头位置。
    eye: Vec3,
    /// 出生点脚下地面上方的一格。
    origin: [Coord; 3],
}

impl Stepper {
    /// 打开 `dir` 里已经建好的世界（允许作弊指令），等出生点周围的区块到齐。
    pub fn open(dir: &Path, view: StreamConfig) -> Result<Self, String> {
        let meta = mw_save::read_world_meta(dir).map_err(|e| e.to_string())?;
        let floor = meta.spawn.ok_or("world has no spawn point")?;
        let (net, game) = Headless::open(dir, view, true)?;
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut bench = Self {
            game,
            items,
            inv,
            net,
            mode: Mode::Survival,
            notices: Vec::new(),
            cues: Vec::new(),
            opened: None,
            eye: Vec3::ZERO,
            origin: floor.map(|v| v as Coord),
        };
        bench.until("区块到齐", |b| {
            (-2..=2).all(|dx| {
                (-2..=2).all(|dz| (-1..3).all(|dy| b.game.block(b.at(dx, dy, dz)).is_some()))
            })
        })?;
        bench.land()?;
        Ok(bench)
    }

    /// 相对出生点的一格。
    pub fn at(&self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        let [x, y, z] = self.origin;
        BlockPos::new(x, y, z).offset([dx, dy, dz])
    }

    /// 客户端走一帧：收、处理输入、发。服务端不推进。
    pub fn frame(&mut self, input: FrameInput) {
        self.net.receive(&mut self.game, &self.items, &mut self.inv);
        let mut survival = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: self.mode,
        };
        let out = self.game.frame_with(&input, DT, &mut survival);
        self.eye = out.camera.eye.as_vec3();
        self.notices.extend(out.notices);
        self.cues.extend(out.space_mining);
        self.opened = out.chest.or(self.opened);
        self.net.send(&mut self.game, DT);
        std::thread::sleep(Duration::from_millis(2));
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
    /// 拍数里含回话在路上的时间，不要拿它断言耗时；要卡拍数用 [`Self::beats`] 加查询。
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
        let line = format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z);
        self.command(line, |b| b.game.block(pos) == Some(id))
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

    /// 准星移到相对出生点的一点上。
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let point = Vec3::new(x as f32, y as f32, z as f32) + Vec3::from_array(rel);
        for _ in 0..4 {
            let player = self.game.player();
            let to = point - self.eye;
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.).rem_euclid(turn) - turn / 2.;
            let delta = Vec2::new(dyaw, player.look.pitch - pitch) / player.cfg.sensitivity;
            self.frame(FrameInput {
                mouse_delta: delta,
                ..Default::default()
            });
        }
    }

    /// 朝视线方向走 `n` 帧。
    pub fn walk(&mut self, n: usize) {
        for _ in 0..n {
            let movement = MoveInput {
                forward: 1.,
                ..Default::default()
            };
            self.frame(FrameInput {
                movement,
                ..Default::default()
            });
        }
    }

    /// 右键点一下，等回话。
    pub fn click(&mut self) -> Result<(), String> {
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.settle()
    }

    /// 按住左键直到相对出生点的那一格空了。
    pub fn dig(&mut self, rel: [i32; 3]) -> Result<(), String> {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let deadline = Instant::now() + PATIENCE;
        while self.game.block(pos) != Some(mw_world::AIR) {
            if Instant::now() >= deadline {
                return Err("cannot dig the block".into());
            }
            self.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        self.settle()
    }

    /// 存档后关掉服务和会话。重开用 [`Self::open`]。
    pub fn close(self, dir: &Path) -> Result<(), String> {
        self.net.save(dir)
    }
}
