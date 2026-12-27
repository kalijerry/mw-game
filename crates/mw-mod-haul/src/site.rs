//! 认得哪些方块、怎么量一格路，和一个世界里的大件运输状态。

use std::collections::{BTreeMap, BTreeSet};

use mw_heavyhaul::{Cell, Delivery, Depot, Mode, Pos, YardIo, YardView, DECK_BRIDGE, ROAD_BRIDGE};
use mw_runtime::{coord, Coord};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent, AIR, CHUNK_SIZE};

/// 本模块认的方块名，不带 `base:`。
pub const KEYS: [&str; 8] = [
    "haul_road",
    "haul_deck",
    "haul_buoy",
    "haul_yard",
    "haul_pad",
    "haul_jig",
    "haul_crane",
    "haul_crane_heavy",
];

/// 头顶往上量这么多格。
const HEADROOM: i32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Road,
    Deck,
    Buoy,
    Yard,
    Pad,
    Jig,
    Crane(u8),
}

const PARTS: [Part; 8] = [
    Part::Road,
    Part::Deck,
    Part::Buoy,
    Part::Yard,
    Part::Pad,
    Part::Jig,
    Part::Crane(0),
    Part::Crane(1),
];

/// 一个世界里的全部大件运输。
#[derive(Clone, Debug, Default)]
pub struct HaulSite {
    parts: BTreeMap<BlockId, Part>,
    depot: Depot,
    /// 按区块归好的已登记位置，区块载入时只核对本区块的。
    seen: BTreeMap<mw_world::ChunkPos, BTreeSet<Pos>>,
}

fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

impl HaulSite {
    /// 按方块表认出本模块的方块；没有的就认不出。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut parts = BTreeMap::new();
        for (name, part) in KEYS.iter().zip(PARTS) {
            if let Some(first) = blocks.lookup(&format!("base:{name}")) {
                let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                for turn in 0..n {
                    parts.insert(BlockId(first.0 + u32::from(turn)), part);
                }
            }
        }
        Self {
            parts,
            ..Self::default()
        }
    }

    /// 喂世界变化，返回拆掉的发运场名下在途的料（按物品键）。
    pub fn apply(
        &mut self,
        world: &World,
        events: &[WorldEvent],
    ) -> Vec<(BlockPos, Vec<(&'static str, u32)>)> {
        let mut shed = Vec::new();
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    self.put(world, pos, new, &mut shed);
                    // 下面的路格净空跟着变，上面那格的悬空跟着变。
                    for dy in (-HEADROOM..=1).filter(|&d| d != 0) {
                        self.remeasure(world, pos.offset([0, dy, 0]), &mut shed);
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let known = self.seen.get(&c).into_iter().flatten();
                    for pos in known.map(|p| at(*p)).collect::<Vec<_>>() {
                        self.remeasure(world, pos, &mut shed);
                    }
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    if !chunk.present().any(|id| self.parts.contains_key(&id)) {
                        continue;
                    }
                    let cell = |c: Coord, l: u8| c * coord(CHUNK_SIZE) + Coord::from(l);
                    let found: Vec<(BlockPos, BlockId)> = chunk
                        .iter()
                        .filter(|(_, id)| self.parts.contains_key(id))
                        .map(|(p, id)| {
                            let (x, y, z) = (cell(c.x, p.x), cell(c.y, p.y), cell(c.z, p.z));
                            (BlockPos::new(x, y, z), id)
                        })
                        .collect();
                    for (pos, id) in found {
                        self.put(world, pos, id, &mut shed);
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        shed
    }

    /// 已经登记过的位置重量一遍。
    fn remeasure(
        &mut self,
        world: &World,
        pos: BlockPos,
        shed: &mut Vec<(BlockPos, Vec<(&'static str, u32)>)>,
    ) {
        if self.depot.grid().get(key(pos)).is_none() {
            return;
        }
        if let Some(id) = world.block(pos) {
            self.put(world, pos, id, shed);
        }
    }

    /// 量一格路；上下的区块没载入时沿用上次的结论。
    fn measure(&self, world: &World, pos: BlockPos, part: Part) -> Cell {
        let old = self.depot.grid().get(key(pos));
        let mut clearance = None;
        for dy in 1..=HEADROOM {
            match world.block(pos.offset([0, dy, 0])) {
                Some(AIR) => {}
                Some(_) => {
                    clearance = Some(dy.unsigned_abs() - 1);
                    break;
                }
                None => {
                    clearance = old.and_then(|c| c.clearance);
                    break;
                }
            }
        }
        let bridge = match (part, world.block(pos.offset([0, -1, 0]))) {
            (Part::Buoy, _) => None,
            (Part::Deck, Some(AIR)) => Some(DECK_BRIDGE),
            (_, Some(AIR)) => Some(ROAD_BRIDGE),
            (_, Some(_)) => None,
            (_, None) => old.and_then(|c| c.bridge),
        };
        let mode = if part == Part::Buoy {
            Mode::Water
        } else {
            Mode::Road
        };
        Cell {
            mode,
            clearance,
            bridge,
        }
    }

    /// `pos` 现在是 `block`。
    fn put(
        &mut self,
        world: &World,
        pos: BlockPos,
        block: BlockId,
        shed: &mut Vec<(BlockPos, Vec<(&'static str, u32)>)>,
    ) {
        let p = key(pos);
        let part = self.parts.get(&block).copied();
        if part.is_none() {
            let known = self.seen.get_mut(&pos.chunk());
            if !known.is_some_and(|set| set.remove(&p)) {
                return;
            }
        } else {
            self.seen.entry(pos.chunk()).or_default().insert(p);
        }
        let cell = match part {
            Some(part @ (Part::Road | Part::Deck | Part::Buoy)) => {
                Some(self.measure(world, pos, part))
            }
            _ => None,
        };
        self.depot.grid_mut().set(p, cell);
        // 原来是别的东西时先拆掉。
        let same_yard = part == Some(Part::Yard) && self.depot.view(p).is_some();
        if !same_yard {
            let back = self.depot.remove(p);
            if !back.is_empty() {
                shed.push((pos, back));
            }
        }
        match part {
            Some(Part::Yard) => self.depot.add_yard(p),
            Some(Part::Pad) => self.depot.add_pad(p),
            Some(Part::Jig) => self.depot.add_jig(p),
            Some(Part::Crane(kind)) => self.depot.add_crane(p, kind),
            Some(Part::Road | Part::Deck | Part::Buoy) | None => {}
        }
    }

    /// 按游戏时间推进。
    pub fn advance(&mut self, ms: u64, io: &mut dyn YardIo) {
        self.depot.advance(ms, io);
    }

    /// 发运场页面的内容；不是发运场为 `None`。
    pub fn view(&self, yard: BlockPos) -> Option<YardView> {
        self.depot.view(key(yard))
    }

    /// 换要发的件，编号见 [`JOBS`](mw_heavyhaul::JOBS)。
    pub fn set_job(&mut self, yard: BlockPos, job: u8) -> bool {
        self.depot.set_job(key(yard), job)
    }

    /// 换拆成几段运。
    pub fn set_parts(&mut self, yard: BlockPos, parts: u8) -> bool {
        self.depot.set_parts(key(yard), parts)
    }

    /// 取走上次以来的交货记录。
    pub fn take_done(&mut self) -> Vec<Delivery> {
        self.depot.take_done()
    }

    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        self.depot.save()
    }

    /// 从字节读回，替换现有状态；读不出时保持原样。
    pub fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        let depot = Depot::load(bytes).map_err(|e| e.to_string())?;
        self.seen.clear();
        for p in depot.positions() {
            self.seen.entry(at(p).chunk()).or_default().insert(p);
        }
        self.depot = depot;
        Ok(())
    }
}
