//! 锚点、放缆进度和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use crate::climb::{Down, Haul, Pod, MAX_CLIMBERS};
use mw_tether::{Anchor, Cable, Direction, Segment, Supply};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};

/// 缆的设计载重，公斤（暂定）。
pub const DESIGN_KG: u32 = 40_000;
/// 放下一段缆要多少游戏毫秒（暂定）。
pub const LOWER_MS: u64 = 60_000;
/// 放缆时锚点每秒用多少电（暂定）。
pub const ANCHOR_POWER: u64 = 200;
/// 缆段物品出厂的股数和品质。
const SEGMENT: Segment = Segment {
    strands: 3,
    quality: 1_000,
};
pub(crate) type Pos = [Coord; 3];

/// 锚点的进货口：宿主接到管道能碰到的库存上。
pub trait AnchorIo {
    /// 从锚点的进货格取走一段缆；没有返回 `false`。
    fn take_segment(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走爬升器。
    fn take_climber(&mut self, anchor: BlockPos) -> bool;
    /// 进货格里有没有爬升器。
    fn has_climber(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走一座会车站。
    fn take_station(&mut self, anchor: BlockPos) -> bool;
    /// 进货格里有没有会车站。
    fn has_station(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走一卷导电芯。
    fn take_core(&mut self, anchor: BlockPos) -> bool;
    /// 进货格里有没有导电芯。
    fn has_core(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走一个 `wanted` 认的货舱。
    fn take_pod(&mut self, anchor: BlockPos, wanted: &dyn Fn(Pod) -> bool) -> Option<Pod>;
    /// 货舱到了轨道站；站上收不下返回假，原舱带回。
    fn deliver(&mut self, pod: Pod) -> bool;
    /// 下行车落地，把带回的东西放进锚点出货格；放不下返回假。
    fn unload(&mut self, anchor: BlockPos, pod: Pod, back: Down) -> bool;
}

/// 停着的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stall {
    /// 进货格里没有缆段。
    NoSegment,
    /// 供电不够。
    Power,
    /// 缆通了，还没装爬升器。
    NoClimber,
    /// 爬升器在地面等货舱。
    NoPod,
}

/// 一个锚点的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorView {
    /// 锚点类型。
    pub anchor: Anchor,
    /// 已经放下几段。
    pub lowered: u32,
    /// 接到地面一共要几段。
    pub segments: u32,
    /// 正在放的这一段走了多少毫秒；手上没有缆段时为零。
    pub progress_ms: u64,
    /// 通缆后能吊的公斤数，没接到地面为零。
    pub capacity_kg: u32,
    /// 停着的原因；正在放或已经通缆为 `None`。
    pub stall: Option<Stall>,
    /// 装上的爬升器台数。
    pub climbers: u8,
    /// 装上的会车站数。
    pub stations: u8,
    /// 缆里穿了导电芯。
    pub core: bool,
    /// 船坞转运仓接上了几段，满 [`crate::DOCK_SECTIONS`] 段算建成。
    pub dock: u8,
    /// 每台爬升器这一班；在地面为 `None`。
    pub cars: [Option<Ride>; MAX_CLIMBERS],
    /// 这根缆上爬升器单程要多少毫秒。
    pub one_way_ms: u64,
}

/// 在途的一班车。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ride {
    /// 带的货舱。
    pub pod: Pod,
    /// 从发车起走了多少毫秒：前一半上行，后一半下行。
    pub ms: u64,
    /// 下行带着的东西。
    pub back: Option<Down>,
}

/// 拆掉的锚点名下还能退回的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrapped {
    /// 锚点位置。
    pub pos: BlockPos,
    /// 放下的和手上的缆段数。
    pub segments: u32,
    /// 爬升器台数。
    pub climbers: u8,
    /// 会车站数。
    pub stations: u8,
    /// 导电芯。
    pub core: bool,
    /// 船坞上接好的舱段数。
    pub dock: u8,
    /// 还没送到和原样带回的货舱。
    pub pods: [Option<Pod>; MAX_CLIMBERS],
    /// 加工好还没卸下的成品，按做它的舱记。
    pub goods: [Option<Pod>; MAX_CLIMBERS],
}

#[derive(Clone, Debug)]
pub(crate) struct State {
    pub(crate) cable: Cable,
    /// 手上这一段已经放了多久；`None` 表示还没取到缆段。
    pub(crate) running: Option<u64>,
    pub(crate) powered: bool,
    pub(crate) climbers: u8,
    pub(crate) stations: u8,
    pub(crate) core: bool,
    pub(crate) dock: u8,
    pub(crate) cars: [Option<Haul>; MAX_CLIMBERS],
    /// 班表的钟，一个来回一圈。
    pub(crate) clock: u64,
}

impl State {
    pub(crate) fn new(anchor: Anchor) -> Self {
        Self {
            cable: Cable::new(anchor, DESIGN_KG),
            running: None,
            powered: true,
            climbers: 0,
            stations: 0,
            core: false,
            dock: 0,
            cars: [None; MAX_CLIMBERS],
            clock: 0,
        }
    }

    /// 通缆后要从电网取多少电：放缆算一份；之后按在途的车算，导电芯省一些，下行车还能回送。
    pub(crate) fn demand(&self) -> u64 {
        if !self.cable.anchored() {
            return ANCHOR_POWER;
        }
        let up = self.hauling_up();
        if !self.core {
            return ANCHOR_POWER * up;
        }
        let segments = self.cable.anchor().segments();
        let laser = Supply::Laser.permille(Direction::Up, segments).0;
        let (drawn, _) = Supply::Core.permille(Direction::Up, segments);
        let (_, back) = Supply::Core.permille(Direction::Down, segments);
        let down = self.hauling_down();
        (ANCHOR_POWER * drawn / laser * up).saturating_sub(ANCHOR_POWER * back / laser * down)
    }

    pub(crate) fn lower_one(&mut self) {
        // 出厂缆段一定过试验，放满之后也不会再取新段。
        let _ = self.cable.lower(SEGMENT);
    }
}

/// 一个世界里的全部缆绳锚点。
#[derive(Clone, Debug, Default)]
pub struct TetherSite {
    pub(crate) anchor_blocks: BTreeSet<BlockId>,
    pub(crate) water: BTreeSet<BlockId>,
    pub(crate) anchors: BTreeMap<Pos, State>,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl TetherSite {
    /// 按方块表认出锚点（`anchor` 不带 `base:`）和水；没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry, anchor: &str) -> Self {
        let all = |name: &str| {
            let first = blocks.lookup(&format!("base:{name}"));
            first.into_iter().flat_map(|first| {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                (0..n).map(move |i| BlockId(first.0 + u32::from(i)))
            })
        };
        Self {
            anchor_blocks: all(anchor).collect(),
            water: all("water").collect(),
            anchors: BTreeMap::new(),
        }
    }

    /// 放缆和爬升器上行时每秒要多少电。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let all = self.anchors.iter();
        all.map(|(p, s)| (at(*p), s.demand()))
            .filter(|d| d.1 > 0)
            .collect()
    }

    /// 告诉某个锚点这一段电够不够。
    pub fn set_power(&mut self, anchor: BlockPos, on: bool) {
        if let Some(s) = self.anchors.get_mut(&key(anchor)) {
            s.powered = on;
        }
    }

    /// 按游戏时间推进 `ms` 毫秒。分几步推进结果一致。
    pub fn advance(&mut self, ms: u64, io: &mut dyn AnchorIo) {
        for (&p, s) in &mut self.anchors {
            let mut left = ms;
            if s.cable.anchored() {
                s.run(at(p), ms, io);
                continue;
            }
            while s.powered && !s.cable.anchored() {
                if s.running.is_none() && !io.take_segment(at(p)) {
                    break;
                }
                let done = s.running.unwrap_or(0);
                let step = left.min(LOWER_MS - done);
                left -= step;
                if done + step < LOWER_MS {
                    s.running = Some(done + step);
                    break;
                }
                s.running = None;
                s.lower_one();
                if left == 0 {
                    break;
                }
            }
        }
    }

    /// 全部锚点和它们的状态。
    pub fn views(&self) -> impl Iterator<Item = (BlockPos, AnchorView)> + '_ {
        self.anchors.iter().map(|(p, s)| (at(*p), s.view()))
    }

    /// `pos` 处锚点的状态；不是锚点为 `None`。
    pub fn view(&self, pos: BlockPos) -> Option<AnchorView> {
        self.anchors.get(&key(pos)).map(State::view)
    }
}
