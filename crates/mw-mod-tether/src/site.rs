//! 锚点、放缆进度和按游戏时间推进。

use std::collections::{BTreeMap, BTreeSet};

use crate::climb::{one_way, Haul, Pod};
use mw_tether::{Anchor, Cable, Segment};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, Coord, World, WorldEvent};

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
/// 到这个高度算山顶（暂定）。
const PEAK: Coord = 110;
/// 水平这么多格以内有水算海上平台。
const SHORE: i32 = 3;

pub(crate) type Pos = [Coord; 3];

/// 锚点的进货口：宿主接到管道能碰到的库存上。
pub trait AnchorIo {
    /// 从锚点的进货格取走一段缆；没有返回 `false`。
    fn take_segment(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走爬升器。
    fn take_climber(&mut self, anchor: BlockPos) -> bool;
    /// 从进货格取走一个货舱。
    fn take_pod(&mut self, anchor: BlockPos) -> Option<Pod>;
    /// 货舱到了轨道站。
    fn deliver(&mut self, pod: Pod);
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
    /// 装了爬升器。
    pub climber: bool,
    /// 在途的货舱和离地高度（千分之一）；下行时高度递减。
    pub haul: Option<(Pod, u32)>,
}

/// 拆掉的锚点名下还能退回的东西。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scrapped {
    /// 锚点位置。
    pub pos: BlockPos,
    /// 放下的和手上的缆段数。
    pub segments: u32,
    /// 爬升器。
    pub climber: bool,
    /// 还没送到的货舱。
    pub pod: Option<Pod>,
}

#[derive(Clone, Debug)]
pub(crate) struct State {
    pub(crate) cable: Cable,
    /// 手上这一段已经放了多久；`None` 表示还没取到缆段。
    pub(crate) running: Option<u64>,
    pub(crate) powered: bool,
    pub(crate) climber: bool,
    pub(crate) haul: Option<Haul>,
}

impl State {
    pub(crate) fn new(anchor: Anchor) -> Self {
        Self {
            cable: Cable::new(anchor, DESIGN_KG),
            running: None,
            powered: true,
            climber: false,
            haul: None,
        }
    }

    pub(crate) fn lower_one(&mut self) {
        // 出厂缆段一定过试验，放满之后也不会再取新段。
        let _ = self.cable.lower(SEGMENT);
    }
}

/// 一个世界里的全部缆绳锚点。
#[derive(Clone, Debug, Default)]
pub struct TetherSite {
    anchor_blocks: BTreeSet<BlockId>,
    water: BTreeSet<BlockId>,
    pub(crate) anchors: BTreeMap<Pos, State>,
}

pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

fn at(p: Pos) -> BlockPos {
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

    /// 喂世界变化；返回拆掉的锚点名下的东西。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) -> Vec<Scrapped> {
        let mut dropped = Vec::new();
        for event in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *event {
                if !self.anchor_blocks.contains(&new) {
                    if let Some(gone) = self.anchors.remove(&key(pos)) {
                        let held = u32::from(gone.running.is_some());
                        let top = one_way(gone.cable.anchor().segments());
                        dropped.push(Scrapped {
                            pos,
                            segments: gone.cable.lowered() + held,
                            climber: gone.climber,
                            pod: gone.haul.filter(|h| h.ms < top).map(|h| h.pod),
                        });
                    }
                } else if !self.anchors.contains_key(&key(pos)) {
                    let state = State::new(self.site_of(world, pos));
                    self.anchors.insert(key(pos), state);
                }
            }
        }
        dropped
    }

    fn site_of(&self, world: &World, pos: BlockPos) -> Anchor {
        let wet = (-SHORE..=SHORE).any(|x| {
            (-SHORE..=SHORE).any(|z| {
                let near = world.block(pos.offset([x, -1, z]));
                near.is_some_and(|id| self.water.contains(&id))
            })
        });
        if wet {
            Anchor::Sea
        } else if pos.y >= PEAK {
            Anchor::Mountain
        } else {
            Anchor::Plain
        }
    }

    /// 放缆和爬升器上行时每秒要多少电。
    pub fn demands(&self) -> Vec<(BlockPos, u64)> {
        let busy = |s: &State| !s.cable.anchored() || s.hauling_up();
        let need = |s: &State| if busy(s) { ANCHOR_POWER } else { 0 };
        let all = self.anchors.iter();
        all.map(|(p, s)| (at(*p), need(s)))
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

    /// `pos` 处锚点的状态；不是锚点为 `None`。
    pub fn view(&self, pos: BlockPos) -> Option<AnchorView> {
        self.anchors.get(&key(pos)).map(State::view)
    }
}
