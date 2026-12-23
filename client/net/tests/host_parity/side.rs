//! 一边的游戏加背包。脚本只通过这里动手和观察，两种宿主的差别都收在里面。

use glam::{DVec3, Vec2};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_net_glue::Headless;
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_world::{coord, BlockPos, BlockRegistry, Coord};
use std::{path::PathBuf, sync::Arc, time::Duration, time::Instant};

pub const SEED: i64 = 123;
const DT: f32 = 0.05;

/// 脚本记下的观察，按顺序比较。
pub type Seen = Vec<(String, String)>;

pub struct Side {
    pub(crate) game: VoxelGame,
    pub(crate) items: Arc<ItemRegistry>,
    pub(crate) inv: PlayerInv,
    pub(crate) net: Option<Headless>,
    eye: DVec3,
    /// 打开着的箱子或熔炉。
    pub(crate) boxed: Option<BlockPos>,
    /// 这次右键要开的箱子或熔炉。
    pub(crate) asked: Option<BlockPos>,
    /// 这次右键要开的机器，或只是可使用的方块。
    opened: Option<BlockPos>,
    walking: bool,
    /// 出生点脚下那块地面上方的一格，场地按它定位。
    origin: [Coord; 3],
    pub seen: Seen,
    /// 见过的最低生命：回血快慢跟游戏时间走，两边不一样。
    pub(crate) lowest: u32,
}

impl Side {
    pub fn single(dir: PathBuf) -> Self {
        let origin = origin(&dir);
        let game = VoxelGame::open(Some(dir), SEED, crate::cfg()).unwrap();
        Self::ready(game, None, origin)
    }

    pub fn hosted(dir: PathBuf) -> Self {
        let origin = origin(&dir);
        // 场地靠作弊命令搭。
        let (net, game) = Headless::open(&dir, crate::cfg(), true).unwrap();
        Self::ready(game, Some(net), origin)
    }

    /// 进程内服务，场地搭在 `at`。人先以创造模式传送过去，边掉边铺好落脚处，再传送回来站稳。
    pub fn hosted_at(dir: PathBuf, at: [Coord; 3]) -> Self {
        let (net, game) = Headless::open(&dir, crate::cfg(), true).unwrap();
        let mut side = Self::new(game, Some(net), at);
        side.until("进服", |s| s.game.remote_ready());
        side.order("/gamemode creative").unwrap();
        let [x, y, z] = at;
        let go = format!("/tp {x} {y} {z}");
        let floor = format!("/setblock {x} {} {z} base:stone", y - 1);
        // 刚进服时服务端还没收到第一次位置上报，不认得人在哪。
        side.until("传送", |s| s.order(&go).is_ok());
        side.order(&floor).unwrap();
        side.order(&go).unwrap();
        side.prepare();
        side.order("/gamemode survival").unwrap();
        side.lowest = u32::MAX;
        side
    }

    /// 发一条指令，等到回执；没成功时返回原因。
    fn order(&mut self, line: &str) -> Result<(), String> {
        let net = self.net.as_mut().unwrap();
        net.replies.clear();
        net.server_command(line.to_owned());
        self.until(line, |s| !s.net.as_ref().unwrap().replies.is_empty());
        let (ok, message) = self.net.as_ref().unwrap().replies[0].clone();
        ok.then_some(()).ok_or(message)
    }

    /// 等人落稳，再在脚边搭一块 5×5 的石头台面，上面三层清空。
    fn ready(game: VoxelGame, net: Option<Headless>, origin: [Coord; 3]) -> Self {
        let mut side = Self::new(game, net, origin);
        side.prepare();
        side
    }

    fn new(game: VoxelGame, net: Option<Headless>, origin: [Coord; 3]) -> Self {
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        Self {
            game,
            items,
            inv,
            net,
            eye: DVec3::ZERO,
            boxed: None,
            asked: None,
            opened: None,
            walking: false,
            origin,
            seen: Vec::new(),
            lowest: u32::MAX,
        }
    }

    fn prepare(&mut self) {
        let side = self;
        side.until("区块到齐", |s| {
            (-2..=2).all(|dx| {
                (-2..=2).all(|dz| (-2..3).all(|dy| s.game.block(s.at(dx, dy, dz)).is_some()))
            })
        });
        for dx in -2..=2 {
            for dz in -2..=2 {
                for dy in 0..3 {
                    side.set([dx, dy, dz], "base:air");
                }
                side.set([dx, -1, dz], "base:stone");
            }
        }
        side.frames(40);
    }

    pub fn at(&self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        let [x, y, z] = self.origin;
        BlockPos::new(x + coord(dx), y + coord(dy), z + coord(dz))
    }

    pub(crate) fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "等待超时：{what}");
            self.frame(FrameInput::default());
        }
    }

    pub fn frame(&mut self, input: FrameInput) {
        if let Some(net) = &mut self.net {
            net.receive(&mut self.game, &self.items, &mut self.inv);
        }
        let mut survival = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        let out = self.game.frame_with(&input, DT, &mut survival);
        self.eye = out.camera.eye;
        self.lowest = self.lowest.min(self.game.vitals_view().health);
        self.asked = out.chest.or(out.furnace).or(self.asked);
        self.opened = out.opened.or(self.opened);
        if let Some(net) = &mut self.net {
            net.send(&mut self.game, DT);
            net.tick().unwrap();
        }
        // 走路时要实时走：会话按墙钟推速度、服务端按拍数算租约。
        std::thread::sleep(Duration::from_millis(if self.walking { 50 } else { 2 }));
    }

    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(FrameInput::default());
        }
    }

    /// 等在途操作有回执，再走一秒半游戏时间。
    pub fn settle(&mut self) {
        self.until("命令回执", |s| {
            s.net.as_ref().is_none_or(|n| n.pending.is_empty())
        });
        self.frames(30);
        // 区块更新走会话线程，按墙钟再等一会儿；单机没有这一段。
        let deadline = Instant::now() + Duration::from_millis(700);
        while self.net.is_some() && Instant::now() < deadline {
            self.frame(FrameInput::default());
        }
    }

    /// 把场地里相对原点的一格改成 `block`。
    pub fn set(&mut self, rel: [i32; 3], block: &str) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let id = self.game.registry().lookup(block).expect(block);
        if self.game.block(pos) == Some(id) {
            return;
        }
        match &self.net {
            Some(net) => {
                net.server_command(format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z));
                self.until(block, |s| s.game.block(pos) == Some(id));
            }
            None => assert!(self.game.set_block(pos, id).is_some(), "放不下 {block}"),
        }
    }

    /// 往背包里放 `count` 个 `key`，并拿在手上。
    pub fn hold(&mut self, key: &str, count: u32) {
        let item = self.items.id(key).expect(key);
        match &self.net {
            Some(net) => {
                net.server_command(format!("/give {key} {count}"));
                self.until(key, |s| s.count(key) >= count);
            }
            None => {
                let free = (0..9).find(|&i| self.inv.inv.get(i).is_none()).unwrap();
                self.inv.inv.set(free, Some(ItemStack::new(item, count)));
            }
        }
        let slot = (0..9)
            .find(|&i| self.inv.inv.get(i).is_some_and(|s| s.item == item))
            .expect("快捷栏里有这件物品");
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.settle();
    }

    /// 准星移到相对原点的一点上。
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let point =
            DVec3::new(x as f64, y as f64, z as f64) + DVec3::from_array(rel.map(f64::from));
        for _ in 0..4 {
            let player = self.game.player();
            let to = (point - self.eye).as_vec3();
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

    /// 朝视线方向走 `n` 帧，再停稳。
    pub fn walk(&mut self, n: usize) {
        self.walking = self.net.is_some();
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
        self.settle();
        self.walking = false;
    }

    /// 右键点一下。
    pub fn click(&mut self) {
        self.opened = None;
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.use_opened();
        self.settle();
    }

    /// 右键后只等到那一格变了就停：变化有时限的玩法（篝火变色）等久了会变回去。
    pub fn click_until_changed(&mut self, rel: [i32; 3]) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let was = self.game.block(pos);
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.until("方块变化", |s| s.game.block(pos) != was);
    }

    /// 联机时可使用的方块先问是不是机器，不是才发“使用”。
    fn use_opened(&mut self) {
        let Some(at) = self.opened.filter(|_| self.net.is_some()) else {
            return;
        };
        let pos = [at.x, at.y, at.z];
        self.net.as_mut().unwrap().query_machine(pos);
        self.until("机器内容", |s| {
            s.net.as_ref().is_some_and(|n| n.machine.is_some())
        });
        let net = self.net.as_mut().unwrap();
        if net.machine.take().is_some_and(|(_, data)| data.is_none()) {
            // 那里不是机器：改发一次“使用方块”，和桌面端一样。
            net.factory(pos, 5, "use", 1);
        }
    }

    /// 左键点一下。
    pub fn attack(&mut self) {
        self.frame(FrameInput {
            attack_held: true,
            ..Default::default()
        });
        self.frames(1);
        self.settle();
    }

    /// 按住左键直到相对原点的那一格空了。
    pub fn dig(&mut self, rel: [i32; 3]) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.game.block(pos) != Some(mw_world::AIR) {
            assert!(Instant::now() < deadline, "挖不掉");
            self.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        self.settle();
    }

    pub fn count(&self, key: &str) -> u32 {
        let item = self.items.id(key).expect(key);
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let held = slots.flatten().filter(|s| s.item == item);
        held.map(|s| s.count).sum()
    }
}

fn origin(dir: &std::path::Path) -> [Coord; 3] {
    let floor = mw_save::read_world_meta(dir).unwrap().spawn.unwrap();
    floor.map(|v| v as Coord)
}
