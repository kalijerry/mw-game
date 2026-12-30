//! 自动玩家的身体：推进一帧、转头瞄准、换手持、受伤和重生。

use crate::diary::Diary;
use crate::know::Book;
use crate::link::Link;
use crate::sense::Sense;
use glam::Vec3;
use mw_items::{ItemRegistry, PlayerInv, RecipeRegistry};
use mw_play::{Bindings, FrameOutput, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, Hit};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

/// 每次推进的游戏时间，秒。玩家物理每帧最多补十步（每步 1/120 秒），再长就会丢步。
pub const DT: f32 = 0.05;

/// 自动玩家。
pub struct Bot {
    /// 这一局。
    pub game: VoxelGame,
    /// 物品表。
    pub items: Arc<ItemRegistry>,
    /// 配方表。
    pub recipes: Arc<RecipeRegistry>,
    /// 背包。
    pub inv: PlayerInv,
    /// 物品来源表。
    pub book: Book,
    /// 记账。
    pub diary: Diary,
    /// 看到过什么。
    pub sense: Sense,
    /// 已经留给某个目标、不能挪用的料。
    pub kept: BTreeMap<String, u32>,
    /// 世界种子，找地下水脉用；接进程内服务时客户端的世界里读不到。
    pub(crate) seed: i64,
    /// 自己摆下的方块，找路时不许挖穿。
    pub mine: BTreeSet<[Coord; 3]>,
    /// 建好的厂房占的两角（含）：里面的方块一概不挖，拆了墙和门厂房就停工。
    pub(crate) built: Option<[BlockPos; 2]>,
    /// 各处摆的是什么，走远了没载入也记得。
    pub placed_as: BTreeMap<[Coord; 3], String>,
    /// 搭好的熔铸线：化料的和浇铸的各是什么，化料机在哪。
    pub(crate) foundries: Vec<(String, String, BlockPos)>,
    /// 上一帧的结果。
    pub last: Option<FrameOutput>,
    /// 本里程碑的截止时刻，累计秒数。
    pub deadline: f64,
    /// 正在凑的东西，从外到里。防止做法绕圈。
    pub chasing: Vec<String>,
    /// 先备了料的做法：做这件东西时只走这一条，免得备的料和做的对不上。
    pub pinned: BTreeMap<String, crate::know::Way>,
    /// 走着找东西：这种方块看见的块数一变多就停下。
    pub watch: Option<(BlockId, usize)>,
    /// 正在过夜或收尸，不再为这两件事打断自己。
    pub resting: bool,
    /// 正在备家当。
    pub kitting: bool,
    /// 还没取回的遗物箱，和去过几次。
    pub graves: Vec<(String, BlockPos, u32)>,
    /// 连续死于岩浆的次数。
    pub(crate) lava_deaths: u32,
    /// 纯底座主线试玩时跳过过夜等待（避免反复干等天亮耗时 10 分钟）。
    pub(crate) skip_night_wait: bool,
    /// 自己摆的箱子。
    pub(crate) stashes: Vec<crate::stash::Stash>,
    pub(crate) stowing: bool,
    /// 空岛版：四周是虚空，不出岛去找东西。
    pub(crate) sky: bool,
    /// 空岛版的台面接好了。
    pub(crate) decked: bool,
    /// 空岛版的西侧泥土树台接好了。
    pub(crate) grove_expanded: bool,
    /// 空岛刷石机出货的箱子。
    pub(crate) tap: Option<mw_world::BlockPos>,
    /// 正在浮上去换气。
    pub(crate) surfacing: bool,
    /// 走砸过的格和次数，找路时绕着点。
    pub(crate) sore: BTreeMap<[Coord; 3], u32>,
    held_attack: bool,
    /// 正在打，不再为别的怪打断自己。
    pub(crate) in_fight: bool,
    /// 和够不着的怪僵住以后，到这个时刻前不再理它，累计秒数。
    pub(crate) truce: f64,
    /// 下次自动进食最早时刻，累计秒数。
    pub(crate) eat_cooldown: f64,
    /// 上一帧的血量。
    pub(crate) health: u32,
    /// 接着的进程内服务。
    pub(crate) link: Box<Link>,
    /// 摆东西时蹲着：贴着机器摆，不蹲会变成开它的窗口。
    pub(crate) sneaking: bool,
}

/// 做不下去的原因。
pub type Stuck = String;

impl Bot {
    pub(crate) fn start(game: VoxelGame, link: Box<Link>) -> Self {
        let (items, recipes) = game.shared_catalog();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let book = Book::new(&game);
        let sense = Sense::new(&game);
        Self {
            game,
            items,
            recipes,
            inv,
            book,
            diary: Diary::default(),
            sense,
            kept: BTreeMap::new(),
            seed: 0,
            mine: BTreeSet::new(),
            built: None,
            placed_as: BTreeMap::new(),
            foundries: Vec::new(),
            last: None,
            deadline: f64::INFINITY,
            chasing: Vec::new(),
            pinned: BTreeMap::new(),
            watch: None,
            resting: false,
            kitting: false,
            graves: Vec::new(),
            lava_deaths: 0,
            skip_night_wait: false,
            stashes: Vec::new(),
            stowing: false,
            tap: None,
            sky: false,
            decked: false,
            grove_expanded: false,
            surfacing: false,
            sore: BTreeMap::new(),
            held_attack: false,
            in_fight: false,
            truce: 0.0,
            eat_cooldown: 0.0,
            health: 0,
            link,
            sneaking: false,
        }
    }

    /// 方块与物品的对应。
    pub fn bindings(&self) -> &Bindings {
        self.game.bindings()
    }

    /// 脚的位置。
    pub fn feet(&self) -> Vec3 {
        self.game.player().body.pos.as_vec3()
    }

    /// 眼睛的位置。
    pub fn eye(&self) -> Vec3 {
        self.game.player().body.eye().as_vec3()
    }

    /// 脚所在的格。
    pub fn cell(&self) -> BlockPos {
        let p = self.feet();
        BlockPos::new(
            p.x.floor() as Coord,
            (p.y + 0.05).floor() as Coord,
            p.z.floor() as Coord,
        )
    }

    /// 方块名，没载入为空串。
    pub fn name(&self, p: BlockPos) -> &str {
        self.game
            .block(p)
            .and_then(|b| self.game.registry().def(b))
            .map_or("", |d| d.name.as_str())
    }

    /// 是否超过本里程碑的时限。
    pub fn late(&self) -> bool {
        self.diary.all.total() > self.deadline
    }

    /// 推进一帧。先等脚边的地形载入，那段时间不算进游戏时间。
    pub fn tick(&mut self, input: FrameInput) {
        self.tick_observed(input);
    }

    pub(crate) fn tick_observed(&mut self, input: FrameInput) -> (Option<Hit>, Option<BlockPos>) {
        self.await_ground();
        let input = self.guard(input);
        if input.use_pressed || (input.attack_held && !self.held_attack) {
            self.diary.all.clicks += 1;
        }
        self.held_attack = input.attack_held;
        let before = self.feet();
        let pulled = self.link.net.corrections;
        let out = self.raw_frame(&input, DT);
        let observed = (out.target, out.opened);
        self.diary.pass(f64::from(DT));
        self.diary.all.pulled += self.link.net.corrections - pulled;
        self.diary.all.steps += f64::from((self.feet() - before).with_y(0.0).length());
        for n in &out.notices {
            self.diary.note(format!("提示：{n}"));
        }
        let died = self.link.net.died.is_some();
        let hp = out.vitals.health;
        let hurt = hp < self.health;
        if hurt {
            let near = self.threat(12.0).map_or("环境".to_owned(), |a| a.kind_name);
            self.diary.note(format!("受伤，附近：{near}"));
        }
        self.health = hp;
        self.bury(&out);
        self.last = Some(out);
        if died {
            self.die();
        }
        self.sense.look(&self.game);
        if self.diary.loud && ((self.diary.all.total() / f64::from(DT)) as u64).is_multiple_of(600)
        {
            let at = crate::diary::clock(self.diary.all.total());
            eprintln!(
                "  · {at} 在 {} {:?} 要 {:?}",
                self.feet(),
                self.diary.doing,
                self.chasing
            );
        }
        self.breathe();
        if !self.in_fight && !died {
            self.eat_if_needed();
        }
        // 被远处射中也要还手，不能干站着挨打。
        let calm = self.diary.all.total() < self.truce;
        if !self.in_fight
            && !died
            && !calm
            && self.foe_in_sight(if hurt { 11.0 } else { 4.0 }).is_some()
        {
            self.fight();
        }
        observed
    }

    pub(crate) fn raw_frame(&mut self, input: &FrameInput, dt: f32) -> FrameOutput {
        self.receive();
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        let out = self.game.frame_with(input, dt, &mut s);
        self.send(&out, dt);
        out
    }

    /// 借出背包，给机器窗口之类要背包的入口用。
    pub fn with_survival<R>(
        &mut self,
        f: impl FnOnce(&mut VoxelGame, &mut Survival<'_>) -> R,
    ) -> R {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        f(&mut self.game, &mut s)
    }

    /// 等脚边的地形载入，不算游戏时间。
    pub fn await_ground(&mut self) {
        for _ in 0..5000 {
            let c = self.cell();
            let missing = (-1..=1).any(|x| {
                (-1..=1).any(|y| {
                    (-1..=1).any(|z| {
                        self.game
                            .block(c.offset([x * 16, y * 16, z * 16]))
                            .is_none()
                    })
                })
            });
            if !missing {
                return;
            }
            self.raw_frame(&FrameInput::default(), 0.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        self.diary.note("脚边的地形十秒还没载入");
    }

    /// 什么也不做，等 `secs` 秒。
    pub fn wait(&mut self, secs: f32) {
        for _ in 0..(secs / DT).ceil() as u32 {
            self.tick(FrameInput::default());
        }
    }
}
