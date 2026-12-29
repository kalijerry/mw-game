//! 全部热线：跟踪设备、转移管和冷却块，向电网要电，按游戏整秒推进。

use crate::ids::HotIds;
use crate::power::Client;
use crate::row::HotWait;
use crate::shared::{key, Milestones, Shared};
use crate::tubes::reach;
use mw_decay::{Cell, Kind, Nuclide, Run};
use mw_machine::{Factory, SiteKind, SiteSpec};
use mw_power::ChargeMode;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, WorldEvent, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, RwLock};

/// 四种设备的方块和种类。
pub const DEVICES: [(&str, Kind); 4] = [
    ("base:heavy_target_station", Kind::Target),
    ("base:nuclide_splitter", Kind::Splitter),
    ("base:nuclide_latch", Kind::Latch),
    ("base:nuclide_fixer", Kind::Fixer),
];
/// 两档转移管和每格走多少毫秒。
pub const TUBES: [(&str, u32); 2] = [("base:transfer_tube", 500), ("base:transfer_tube_t7", 125)];
/// 靶冷却块，放在靶站周围一圈，斜角也算。
pub const COOLER: &str = "base:target_cooler";
/// 本模块在电网端子里的名字。
const OWNER: &str = "hot_line";
/// 端子额定最高档位。
const TERMINAL_TIER: u8 = 7;

/// 一台设备的读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotReading {
    /// 设置、在做的料和存料。
    pub cell: Cell,
    /// 停着的原因；在做事时没有。
    pub wait: Option<HotWait>,
    /// 收到束流没有，只对靶站有意义。
    pub beam: bool,
    /// 靶站旁边的冷却块数。
    pub coolers: u8,
    /// 到最近的下一台要几秒：种类与秒数。
    pub next: Vec<(Kind, u32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Device(Kind),
    Tube(u32),
    Cooler,
}

/// 全部热线，单机与独立服务端共用。
pub struct DecaySite {
    kinds: BTreeMap<BlockId, Part>,
    parts: BTreeMap<BlockPos, Part>,
    pub(crate) shared: Arc<RwLock<Shared>>,
    pub(crate) ids: Option<HotIds>,
    /// 读档后或拆掉后等方块来认领的状态。
    pub(crate) pending: BTreeMap<BlockPos, (Cell, BTreeMap<u32, u32>)>,
}

impl DecaySite {
    /// 热线登记为电网端子的设备方块（含各朝向）。
    pub fn terminal_blocks(blocks: &dyn BlockRegistry) -> Vec<BlockId> {
        let mut out = Vec::new();
        for &(name, _) in &DEVICES {
            if let Some(first) = blocks.lookup(name) {
                let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
                out.extend((0..u32::from(turns)).map(|i| BlockId(first.0 + i)));
            }
        }
        out
    }

    /// 把热线客户端装进工厂。物品表缺料时站点不起作用。
    pub fn install(factory: &mut Factory, blocks: &dyn BlockRegistry, ids: Option<HotIds>) -> Self {
        let shared = Arc::new(RwLock::new(Shared::default()));
        if let Some(ids) = ids {
            let client = Client {
                shared: shared.clone(),
                ids,
            };
            factory.plant.add_client(Box::new(client));
        }
        let devices = DEVICES.iter().map(|&(n, k)| (n, Part::Device(k)));
        let tubes = TUBES.iter().map(|&(n, ms)| (n, Part::Tube(ms)));
        let mut kinds = BTreeMap::new();
        for (name, part) in devices.chain(tubes).chain([(COOLER, Part::Cooler)]) {
            // 会转向的方块每个朝向一个编号。
            if let Some(first) = blocks.lookup(name) {
                let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
                kinds.extend((0..u32::from(turns)).map(|i| (BlockId(first.0 + i), part)));
            }
        }
        Self {
            kinds,
            parts: BTreeMap::new(),
            shared,
            ids,
            pending: BTreeMap::new(),
        }
    }

    /// 喂世界事件：设备、管道和冷却块一变就重排管路。
    pub fn apply(&mut self, factory: &mut Factory, world: &dyn BlockAccess, events: &[WorldEvent]) {
        let mut changed = false;
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => {
                    changed |= match self.kinds.get(&new) {
                        Some(&part) => self.parts.insert(pos, part) != Some(part),
                        None => self.parts.remove(&pos).is_some(),
                    };
                }
                WorldEvent::ChunkLoaded(c)
                    if mw_world::chunk_may_have(world, c, |b| self.kinds.contains_key(&b)) =>
                {
                    changed = true;
                    for x in 0..CHUNK_SIZE {
                        for y in 0..CHUNK_SIZE {
                            for z in 0..CHUNK_SIZE {
                                let p = c.origin().offset([x, y, z]);
                                if let Some(&part) = world.block(p).and_then(|b| self.kinds.get(&b))
                                {
                                    self.parts.insert(p, part);
                                }
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        if changed {
            self.refresh(factory);
        }
    }

    fn refresh(&mut self, factory: &mut Factory) {
        let Some(ids) = self.ids else { return };
        let now = factory.plant.now_ms();
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        // 摆法变之前的时间按原来的摆法走完。
        shared.elapse(now, &ids);
        let devices: BTreeMap<BlockPos, Kind> = (self.parts.iter())
            .filter_map(|(&p, part)| match part {
                Part::Device(kind) => Some((p, *kind)),
                _ => None,
            })
            .collect();
        let gone: Vec<BlockPos> = (shared.rows.keys().copied())
            .filter(|p| !devices.contains_key(p))
            .collect();
        for p in gone {
            let row = shared.rows.remove(&p).unwrap_or_default();
            if let Some(cell) = shared.line.remove(key(p)) {
                self.pending.insert(p, (cell, row.owed));
            }
        }
        let tubes: BTreeMap<BlockPos, u32> = (self.parts.iter())
            .filter_map(|(&p, part)| match part {
                Part::Tube(ms) => Some((p, *ms)),
                _ => None,
            })
            .collect();
        for (&p, &kind) in &devices {
            let kept = self.pending.remove(&p).filter(|(c, _)| c.kind == kind);
            let row = shared.rows.entry(p).or_default();
            row.reach = reach(p, &tubes, |q| devices.contains_key(&q));
            // 六个面要留给束流、管道和电缆，所以斜角也算。
            let near = |d: [i32; 3]| self.parts.get(&p.offset(d)) == Some(&Part::Cooler);
            let cube = (0..27).map(|i| [i / 9 - 1, i / 3 % 3 - 1, i % 3 - 1]);
            row.coolers = cube.filter(|&d| near(d)).count() as u8;
            if let Some((cell, owed)) = kept {
                row.owed = owed;
                shared.line.cells.insert(key(p), cell);
            }
            let cells = &mut shared.line.cells;
            cells.entry(key(p)).or_insert_with(|| Cell::new(kind));
        }
        // 零容量、不漏电的储能当锚点，设备自己只做负载。
        let spec = SiteSpec {
            tier: TERMINAL_TIER,
            width: 1,
            priority: 0,
            kind: SiteKind::Store {
                capacity: 0,
                leak: 0,
                charge: ChargeMode::FreeOnly,
            },
        };
        let want: Vec<_> = shared.rows.keys().map(|&p| (p, spec)).collect();
        factory.set_site_terminals_for(OWNER, &want);
        for (&p, row) in &mut shared.rows {
            row.index = factory.power.site_store(p);
        }
    }

    /// 补接晚于站点出现的机器句柄。
    pub fn relink(&mut self, factory: &Factory) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        for (&p, row) in &mut shared.rows {
            if row.machine.as_ref().is_none_or(|w| w.strong_count() == 0) {
                let id = factory.machines.machine_at(p);
                row.machine = id.and_then(|id| factory.plant.machine_handle(id));
            }
        }
    }

    /// 全部靶站的位置，宿主据此问束线。
    pub fn targets(&self) -> Vec<BlockPos> {
        let is = |part: &Part| *part == Part::Device(Kind::Target);
        let all = self.parts.iter().filter(|(_, part)| is(part));
        all.map(|(&p, _)| p).collect()
    }

    /// 告诉站点哪些靶站此刻收得到束流。
    pub fn set_beams(&mut self, fed: &BTreeSet<BlockPos>) {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        for (p, row) in &mut shared.rows {
            row.beam = fed.contains(p);
        }
    }

    /// `pos` 处设备的读数。
    pub fn reading(&self, pos: BlockPos) -> Option<HotReading> {
        let ids = self.ids?;
        let shared = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let row = shared.rows.get(&pos)?;
        let cell = shared.line.cells.get(&key(pos))?;
        let goals: &[Kind] = match cell.kind {
            Kind::Target => &[Kind::Splitter],
            Kind::Splitter => &[Kind::Fixer, Kind::Latch],
            Kind::Latch => &[Kind::Fixer],
            Kind::Fixer => &[],
        };
        let nearest = |&kind: &Kind| {
            let of = |p: &BlockPos| shared.line.cells.get(&key(*p)).map(|c| c.kind);
            let there = row.reach.iter().filter(|(p, _)| of(p) == Some(kind));
            Some((kind, there.map(|(_, &s)| s).min()?))
        };
        Some(HotReading {
            cell: cell.clone(),
            wait: row.wait(cell, shared.blocked(pos), &ids),
            beam: row.beam,
            coolers: row.coolers,
            next: goals.iter().filter_map(nearest).collect(),
        })
    }

    /// 改靶站下一次打多久；在打的这块不变。没变或不是靶站返回假。
    pub fn set_run(&mut self, pos: BlockPos, run: Run) -> bool {
        self.edit(pos, Kind::Target, |c| {
            std::mem::replace(&mut c.run, run) != run
        })
    }

    /// 改分离室挑哪种核素；没变或不是分离室返回假。
    pub fn set_pick(&mut self, pos: BlockPos, pick: Nuclide) -> bool {
        self.edit(pos, Kind::Splitter, |c| {
            std::mem::replace(&mut c.pick, pick) != pick
        })
    }

    fn edit(&mut self, pos: BlockPos, kind: Kind, f: impl FnOnce(&mut Cell) -> bool) -> bool {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let cell = shared.line.cells.get_mut(&key(pos));
        cell.filter(|c| c.kind == kind).is_some_and(f)
    }

    /// 取走上次以来的进展。
    pub fn take_milestones(&mut self) -> Milestones {
        let mut shared = self.shared.write().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut shared.milestones)
    }
}
