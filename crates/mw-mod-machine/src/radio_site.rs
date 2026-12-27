//! 无线接线：记下世界里的天线、控制台和远端终端，勘测两座天线之间的地形，按 `mw_radio` 算链路。
//!
//! 天线紧挨控制台的是起点，紧挨终端的是远端。两座天线之间的直线要全部见过一次（区块载入时记下）
//! 链路才算数；见过的结果和频道、遥控许可都写进存档，读档后区块没载入也照样通。
//! 页面和按钮由宿主接，这里只给状态。
//!
//! 放开了遥控的终端可以停下身边 [`RADIO_REACH`] 格内的加工机器；停机记在这里并写进存档。

use mw_machine::Factory;
use mw_radio::{line_cells, Band, Cell, Payload, Size};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, World, WorldEvent, AIR};
use std::collections::{BTreeMap, BTreeSet};

mod control;
mod links;
mod save;
mod survey;

use survey::Survey;

/// 控制台方块名，不带 `base:`。
pub const RADIO_CONSOLE: &str = "radio_console";
/// 远端终端方块名，不带 `base:`。
pub const RADIO_TERMINAL: &str = "radio_terminal";
/// 终端看得到、停得了机器的范围（三个方向各这么多格）。
pub const RADIO_REACH: i32 = 8;
/// 六种天线：名字、频段、大小。顺序即存档序号。
const ANTENNAS: [(&str, Band, Size); 6] = [
    ("antenna_low", Band::Low, Size::Whip),
    ("antenna_mid", Band::Mid, Size::Whip),
    ("antenna_high", Band::High, Size::Whip),
    ("dish_low", Band::Low, Size::Dish),
    ("dish_mid", Band::Mid, Size::Dish),
    ("dish_high", Band::High, Size::Dish),
];
const NEIGHBOURS: [[i32; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Antenna(u8),
    Console,
    Terminal,
}

/// 一座天线现在的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AntennaState {
    /// 频段。
    pub band: Band,
    /// 大小。
    pub size: Size,
    /// 频道，从 0 起。
    pub channel: u8,
    /// 是否被同频邻居干扰。
    pub jammed: bool,
    /// 还有多少格直线路线没勘测（取最近的一座够得着的同频段天线）。
    pub unsurveyed: Option<u32>,
}

/// 控制台够得到的一座远端终端。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Remote {
    /// 终端位置。
    pub at: BlockPos,
    /// 这条路带得动的内容。
    pub payload: Payload,
    /// 终端是否放开了遥控。
    pub open: bool,
    /// 终端那边的机器是否停着。
    pub stopped: bool,
}

/// 世界里全部无线件。
#[derive(Debug, Default)]
pub struct RadioSite {
    kinds: BTreeMap<BlockId, Kind>,
    pieces: BTreeMap<BlockPos, BlockId>,
    channels: BTreeMap<BlockPos, u8>,
    /// 放开遥控的终端。
    open: BTreeSet<BlockPos>,
    /// 被遥控停机的终端。
    stopped: BTreeSet<BlockPos>,
    /// 眼下按停着的机器。
    held: BTreeSet<BlockPos>,
    /// 按两端坐标记的地形勘测。
    surveys: BTreeMap<(BlockPos, BlockPos), Survey>,
}

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

fn pos([x, y, z]: Cell) -> BlockPos {
    BlockPos::new(x, y, z)
}

impl RadioSite {
    /// 按方块表认出这些件；方块表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let antennas = ANTENNAS.iter().enumerate();
        let named = antennas.map(|(n, a)| (a.0, Kind::Antenna(n as u8))).chain([
            (RADIO_CONSOLE, Kind::Console),
            (RADIO_TERMINAL, Kind::Terminal),
        ]);
        let mut kinds = BTreeMap::new();
        for (name, kind) in named {
            let Some(first) = blocks.lookup(&format!("base:{name}")) else {
                continue;
            };
            for turn in 0..blocks.state(first).map_or(1, |s| s.kind.variants()) {
                kinds.insert(BlockId(first.0 + u32::from(turn)), kind);
            }
        }
        Self {
            kinds,
            ..Self::default()
        }
    }

    /// 处理世界变化：记下件，勘测新路线和变了的路段。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        let mut dirty: BTreeSet<ChunkPos> = BTreeSet::new();
        let mut moved = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    let gone = self.pieces.remove(&pos).is_some();
                    let came = self.kinds.contains_key(&new);
                    if came {
                        self.pieces.insert(pos, new);
                    }
                    moved |= gone || came;
                    dirty.insert(pos.chunk());
                }
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    dirty.insert(at);
                    let before = self.pieces.len();
                    self.pieces
                        .retain(|p, id| p.chunk() != at || world.block(*p) == Some(*id));
                    moved |= self.pieces.len() != before;
                    if !chunk.present().any(|id| self.kinds.contains_key(&id)) {
                        continue;
                    }
                    for (p, id) in chunk.iter().filter(|(_, id)| self.kinds.contains_key(id)) {
                        let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                        moved |= self.pieces.insert(pos, id) != Some(id);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if moved {
            self.pair_up();
        }
        if moved || !dirty.is_empty() {
            for (&(a, b), survey) in &mut self.surveys {
                let cells = line_cells(cell(a), cell(b)).map(pos).enumerate();
                for (i, p) in cells {
                    if survey.seen(i) && !dirty.contains(&p.chunk()) {
                        continue;
                    }
                    if let Some(block) = world.block(p) {
                        let own = self.pieces.contains_key(&p);
                        survey.record(i, block != AIR && !own);
                    }
                }
            }
        }
        if !events.is_empty() {
            self.relink(factory);
        }
    }

    /// 给每对够得着的天线备一份勘测，拆掉的清掉。
    fn pair_up(&mut self) {
        let all = self.antennas();
        let live: BTreeSet<BlockPos> = self.pieces.keys().copied().collect();
        self.channels.retain(|p, _| live.contains(p));
        self.open.retain(|p| live.contains(p));
        self.stopped.retain(|p| live.contains(p));
        let mut wanted = BTreeMap::new();
        for (i, (a_pos, a)) in all.iter().enumerate() {
            for (b_pos, b) in &all[i + 1..] {
                if mw_radio::in_range(a, b) {
                    let steps = line_cells(a.at, b.at).count();
                    let old = self.surveys.remove(&(*a_pos, *b_pos));
                    wanted.insert((*a_pos, *b_pos), old.unwrap_or_else(|| Survey::new(steps)));
                }
            }
        }
        self.surveys = wanted;
    }
}
