//! 记下线路方块，方块一变就重走线路；投运时间按游戏时间累加。

use std::collections::BTreeMap;

use crate::wires::{spans, Wire};
use mw_gridline::{commission_ms, ringed, trace, Cell, Fault, Ground, Line, Pos, SITE};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, WorldEvent};

/// 本模块认的方块，不带 `base:`，和它们各是什么。
pub const BLOCKS: [(&str, Cell); 6] = [
    ("line_bay_t4", Cell::Bay),
    ("bay_switch_t4", Cell::Switchgear),
    ("bay_transformer_t4", Cell::Transformer),
    ("line_tower_straight_t4", Cell::Straight),
    ("line_tower_corner_t4", Cell::Corner),
    ("line_tower_terminal_t4", Cell::Terminal),
];

/// 一个间隔现在的情况。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineView {
    /// 走不通的原因；走通了为 `None`。
    pub fault: Option<Fault>,
    /// 投运进度，千分数。
    pub progress: u32,
    /// 已经送电。
    pub live: bool,
    /// 另有一回同向的线也在送电。
    pub ring: bool,
    /// 线路长度（格）。
    pub length: u64,
    /// 塔数。
    pub towers: usize,
}

/// 走通的一条线和它投运了多久。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub(crate) line: Line,
    pub(crate) done_ms: u64,
}

impl Run {
    pub(crate) fn live(&self) -> bool {
        self.done_ms >= commission_ms(self.line.length)
    }
}

/// 一个世界里的线路。
#[derive(Default)]
pub struct GridlineSite {
    ids: BTreeMap<BlockId, Cell>,
    pub(crate) cells: BTreeMap<Pos, Cell>,
    pub(crate) runs: Vec<Run>,
    faults: BTreeMap<Pos, Fault>,
    /// 画面要的导线跨段，方块一变就重算，不存档。
    pub(crate) wires: Vec<Wire>,
}

/// 世界坐标换成规则用的坐标。
pub(crate) fn key(p: BlockPos) -> Pos {
    [p.x, p.y, p.z]
}

/// 规则坐标换回世界坐标。
pub(crate) fn at(p: Pos) -> BlockPos {
    BlockPos::new(p[0], p[1], p[2])
}

/// 记下的线路方块，其余格子问世界。
struct View<'a> {
    cells: &'a BTreeMap<Pos, Cell>,
    world: &'a World,
}

impl Ground for View<'_> {
    fn cell(&self, pos: Pos) -> Cell {
        if let Some(&cell) = self.cells.get(&pos) {
            return cell;
        }
        match self.world.block(at(pos)) {
            Some(id) if id != mw_world::AIR => Cell::Other,
            _ => Cell::Air,
        }
    }
}

impl GridlineSite {
    /// 按方块名认方块；注册表里没有的跳过。
    pub fn new(blocks: &dyn BlockRegistry) -> Self {
        let ids = BLOCKS
            .iter()
            .flat_map(|&(name, cell)| {
                let first = blocks.lookup(&format!("base:{name}"));
                first.into_iter().flat_map(move |first| {
                    let n = blocks.state(first).map_or(1, |s| s.kind.variants());
                    (0..n).map(move |i| (BlockId(first.0 + u32::from(i)), cell))
                })
            })
            .collect();
        Self {
            ids,
            ..Self::default()
        }
    }

    /// 喂世界变化；动到线路方块或间隔旁边时重走线路。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        let mut dirty = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    dirty |= self.put(pos, new) || self.beside_bay(key(pos));
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    let here: Vec<Pos> = (self.cells.keys().copied())
                        .filter(|&p| at(p).chunk() == c)
                        .collect();
                    for p in here {
                        if let Some(id) = world.block(at(p)) {
                            dirty |= self.put(at(p), id);
                        }
                    }
                    if !chunk.present().any(|id| self.ids.contains_key(&id)) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        if self.ids.contains_key(&id) {
                            let pos = c.origin().offset([p.x, p.y, p.z].map(i32::from));
                            dirty |= self.put(pos, id);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
        if dirty {
            self.rebuild(world);
        }
    }

    /// `pos` 现在是 `block`；和线路无关或没变时返回 `false`。
    fn put(&mut self, pos: BlockPos, block: BlockId) -> bool {
        match self.ids.get(&block) {
            Some(&cell) => self.cells.insert(key(pos), cell) != Some(cell),
            None => self.cells.remove(&key(pos)).is_some(),
        }
    }

    /// 间隔三格范围里的任何方块都可能占掉检修通道。
    fn beside_bay(&self, p: Pos) -> bool {
        self.bays()
            .any(|b| b.iter().zip(p).all(|(x, y)| x.abs_diff(y) <= 3))
    }

    fn bays(&self) -> impl Iterator<Item = Pos> + '_ {
        (self.cells.iter())
            .filter(|(_, &c)| c == Cell::Bay)
            .map(|(&p, _)| p)
    }

    /// 重走全部线路。两端和塔都没变的线保留投运时间；塔和别的线重了的不算。
    fn rebuild(&mut self, world: &World) {
        let ground = View {
            cells: &self.cells,
            world,
        };
        let mut runs: Vec<Run> = Vec::new();
        let mut faults = BTreeMap::new();
        for bay in self.bays() {
            if runs.iter().any(|r| r.line.bays.contains(&bay)) {
                continue;
            }
            match trace(&ground, bay) {
                Ok(line) => {
                    let taken = runs
                        .iter()
                        .find_map(|r| line.towers.iter().find(|t| r.line.towers.contains(t)));
                    if let Some(&tower) = taken {
                        faults.insert(bay, Fault::Broken(tower));
                        continue;
                    }
                    let kept = self.runs.iter().find(|r| {
                        r.line.towers.len() == line.towers.len()
                            && line.towers.iter().all(|t| r.line.towers.contains(t))
                            && line.bays.iter().all(|b| r.line.bays.contains(b))
                    });
                    let done_ms = kept.map_or(0, |r| r.done_ms);
                    runs.push(Run { line, done_ms });
                }
                Err(fault) => {
                    faults.insert(bay, fault);
                }
            }
        }
        faults.retain(|bay, _| !runs.iter().any(|r| r.line.bays.contains(bay)));
        self.runs = runs;
        self.faults = faults;
        self.wires = spans(&self.cells);
    }

    /// 要画的导线跨段。
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    /// 推进投运时间。
    pub fn advance(&mut self, ms: u64) {
        for run in &mut self.runs {
            run.done_ms = run
                .done_ms
                .saturating_add(ms)
                .min(commission_ms(run.line.length));
        }
    }

    /// 现在该配对送电的间隔。
    pub fn pairs(&self) -> Vec<(BlockPos, BlockPos)> {
        (self.runs.iter())
            .filter(|r| r.live())
            .map(|r| (at(r.line.bays[0]), at(r.line.bays[1])))
            .collect()
    }

    /// 记下的全部间隔。
    pub fn all_bays(&self) -> Vec<BlockPos> {
        self.bays().map(at).collect()
    }

    /// `pos` 处间隔的情况；不是间隔为 `None`。
    pub fn view(&self, pos: BlockPos) -> Option<LineView> {
        let p = key(pos);
        if self.cells.get(&p) != Some(&Cell::Bay) {
            return None;
        }
        let Some(run) = self.runs.iter().find(|r| r.line.bays.contains(&p)) else {
            return Some(LineView {
                fault: Some(self.faults.get(&p).copied().unwrap_or(Fault::NoGantry)),
                progress: 0,
                live: false,
                ring: false,
                length: 0,
                towers: 0,
            });
        };
        let need = commission_ms(run.line.length).max(1);
        let others = self.runs.iter().filter(|r| r.live()).map(|r| &r.line);
        Some(LineView {
            fault: None,
            progress: u32::try_from(run.done_ms.min(need) * 1000 / need).unwrap_or(1000),
            live: run.live(),
            ring: run.live() && ringed(&run.line, others),
            length: run.line.length,
            towers: run.line.towers.len(),
        })
    }
}

// 双回判定里“同一座站”的范围要装得下两个隔开检修通道的间隔。
const _: () = assert!(SITE >= 4);
