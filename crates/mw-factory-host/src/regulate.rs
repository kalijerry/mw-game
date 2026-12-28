//! 过程调节器：贴着一台机器放下，三个旋钮对上工艺的脾气，机器就跑得快、用电省。
//!
//! 规则在 [`mw_instrument`]；这里认出旁边机器是哪类工艺，把结论换成机器的调节系数。
//! 没拧过旋钮的调节器不起作用。一台机器贴着几个调节器时，只认坐标最小的那个。
//! 旋钮随工厂存档；机器上的系数不入档，每次推进前重算。

use crate::block_spots::BlockSpots;
use crate::Industry;
use mw_instrument::{Effect, Interlock, Knobs, Process, Regulator};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

const BLOCK: &str = "base:process_regulator";
/// 联锁线，波动千分比。
const TRIP: Interlock = Interlock { trip: 400 };
/// 一条存档记录的字节数。
const RECORD: usize = 27;

/// 机器方块名里的字样和它的工艺。
const PROCESSES: [(&str, Process); 13] = [
    ("electrolyzer", Process::Electrolysis),
    ("alum_cell", Process::Electrolysis),
    ("tower_controller", Process::Distilling),
    ("herb_distillery", Process::Distilling),
    ("chiller", Process::Cooling),
    ("brine_freezer", Process::Cooling),
    ("cold_exchanger", Process::Cooling),
    ("helium_refrigerator", Process::Cooling),
    ("nitrogen_liquefier", Process::Cooling),
    ("kiln", Process::Kiln),
    ("calciner", Process::Kiln),
    ("lehr", Process::Kiln),
    ("glass_melter", Process::Kiln),
];

/// 调节器眼下的情况，窗口用它回显。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegulationView {
    /// 旁边机器的工艺；旁边没有能调节的机器是 `None`。
    pub process: Option<Process>,
    /// 波动千分比和结论；没拧过旋钮或没有机器是 `None`。
    pub effect: Option<(u32, Effect)>,
}

/// 回显行的前缀。行尾带冒号，复制设置时会被略过。
const STATE: &str = "regstate ";
const ORDER: [Process; 4] = [
    Process::Cooling,
    Process::Distilling,
    Process::Electrolysis,
    Process::Kiln,
];
const EFFECTS: [Effect; 4] = [
    Effect::Steady,
    Effect::Plain,
    Effect::Degraded,
    Effect::Tripped,
];

impl RegulationView {
    /// 窗口里带给客户端的一行。
    pub fn line(&self) -> String {
        let process = self
            .process
            .and_then(|p| ORDER.iter().position(|o| *o == p));
        let effect = self.effect.and_then(|(ripple, e)| {
            let e = EFFECTS.iter().position(|o| *o == e)?;
            Some(format!(" {ripple} {e}"))
        });
        let process = process.map_or("-".to_owned(), |p| p.to_string());
        format!("{STATE}{process}{}:", effect.unwrap_or_default())
    }

    /// [`RegulationView::line`] 的逆；别的行为 `None`。
    pub fn parse(line: &str) -> Option<Self> {
        let mut parts = line.strip_prefix(STATE)?.strip_suffix(':')?.split(' ');
        let process = parts.next()?.parse().ok().and_then(|i: usize| ORDER.get(i));
        let effect = parts.next().and_then(|r| {
            let at: usize = parts.next()?.parse().ok()?;
            Some((r.parse().ok()?, *EFFECTS.get(at)?))
        });
        Some(Self {
            process: process.copied(),
            effect,
        })
    }
}

#[derive(Default)]
pub(crate) struct Regulators {
    spots: BlockSpots,
    knobs: BTreeMap<BlockPos, [u8; 3]>,
    kinds: BTreeMap<BlockId, Process>,
    /// 各调节器上一拍认出的工艺。
    seen: BTreeMap<BlockPos, Process>,
    /// 上一拍设过系数的机器，调节器拆掉后要复原。
    applied: BTreeSet<BlockPos>,
}

fn neighbors(pos: BlockPos) -> [BlockPos; 6] {
    [
        [1, 0, 0],
        [-1, 0, 0],
        [0, 1, 0],
        [0, -1, 0],
        [0, 0, 1],
        [0, 0, -1],
    ]
    .map(|d| pos.offset(d))
}

fn judge(process: Process, [gain, integral, damping]: [u8; 3]) -> (u32, Effect) {
    let knobs = Knobs {
        gain,
        integral,
        damping,
    };
    let ripple = Regulator { process, knobs }.ripple();
    (ripple, TRIP.judge(ripple))
}

impl Regulators {
    pub(crate) fn bind(&mut self, blocks: &dyn BlockRegistry) {
        self.spots = BlockSpots::new(blocks.lookup(BLOCK).into_iter().collect());
        self.kinds = (0..blocks.len())
            .filter_map(|i| {
                let id = BlockId(u32::try_from(i).ok()?);
                let name = &blocks.def(id)?.name;
                let kind = PROCESSES.iter().find(|(part, _)| name.contains(part))?;
                Some((id, kind.1))
            })
            .collect();
    }

    pub(crate) fn has(&self, pos: BlockPos) -> bool {
        self.spots.contains(pos)
    }

    pub(crate) fn knobs(&self, pos: BlockPos) -> Option<[u8; 3]> {
        self.knobs.get(&pos).copied()
    }

    /// 这个调节器认出的工艺和结论。
    pub(crate) fn reading(&self, pos: BlockPos) -> Option<(Process, Option<Effect>)> {
        let process = *self.seen.get(&pos)?;
        let effect = self.knobs(pos).map(|k| judge(process, k).1);
        Some((process, effect))
    }

    pub(crate) fn set(&mut self, pos: BlockPos, knobs: [u8; 3]) {
        self.knobs.insert(pos, knobs);
    }

    fn note(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *event {
                // 换掉的方块不带走旋钮。
                if self.spots.contains(pos) && !self.spots.is_kind(new) {
                    self.knobs.remove(&pos);
                }
            }
        }
        self.spots.apply(world, events);
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.knobs.len() * RECORD);
        for (pos, knobs) in &self.knobs {
            for c in [pos.x, pos.y, pos.z] {
                out.extend_from_slice(&c.to_le_bytes());
            }
            out.extend(knobs);
        }
        out
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() % RECORD != 0 {
            return Err("长度不对".to_string());
        }
        self.knobs = bytes
            .chunks_exact(RECORD)
            .map(|r| {
                let at = |i: usize| {
                    let mut b = [0; 8];
                    b.copy_from_slice(&r[i * 8..i * 8 + 8]);
                    Coord::from_le_bytes(b)
                };
                let knobs = [r[24], r[25], r[26]].map(|k| k.min(9));
                (BlockPos::new(at(0), at(1), at(2)), knobs)
            })
            .collect();
        Ok(())
    }
}

impl Industry {
    /// 旁边第一台能调节的机器和它的工艺。
    /// 旁边第一台能调节的机器：它占的那一格、编号和工艺。
    fn regulated_by(&self, pos: BlockPos) -> Option<(BlockPos, usize, Process)> {
        neighbors(pos).into_iter().find_map(|at| {
            let block = self.read_machine(at, |machine| machine.recipe_block())??;
            let id = self.shop.factory.machines.machine_at(at)?;
            Some((at, id, *self.regulators.kinds.get(&block)?))
        })
    }

    /// 全部接着机器的调节器和那台机器的编号。
    pub(crate) fn instrumented(&self) -> Vec<(BlockPos, usize)> {
        let dials = self.regulators.seen.keys();
        dials
            .filter_map(|&dial| Some((dial, self.regulated_by(dial)?.1)))
            .collect()
    }

    /// 按调节器现在的旋钮给旁边机器设系数；控制室停着的机器系数归零。
    pub(crate) fn run_regulators(&mut self, world: &World, events: &[WorldEvent]) {
        self.regulators.note(world, events);
        self.panels.note(world, events);
        let mut seen = BTreeMap::new();
        let mut loops = Vec::new();
        // 占好几格的机器可能贴着几个调节器，按机器编号去重。
        let mut wanted = BTreeMap::new();
        for pos in self.regulators.spots.positions() {
            let Some((at, id, process)) = self.regulated_by(pos) else {
                continue;
            };
            seen.insert(pos, process);
            loops.push((pos, id));
            if let Some(knobs) = self.regulators.knobs(pos) {
                wanted
                    .entry(id)
                    .or_insert_with(|| (at, judge(process, knobs).1.rates()));
            }
        }
        self.regulators.seen = seen;
        for id in self.panels.held(&loops, self.now_ms()) {
            let dial = loops.iter().find(|l| l.1 == id);
            if let Some((at, ..)) = dial.and_then(|l| self.regulated_by(l.0)) {
                wanted.insert(id, (at, (0, 0)));
            }
        }
        let set: BTreeSet<BlockPos> = wanted.values().map(|w| w.0).collect();
        // 先复原再设：同一台机器换了一格记着时不会被复原盖掉。
        for &at in self.regulators.applied.difference(&set) {
            self.shop
                .with_machine(at, |machine| machine.set_regulation(1000, 1000));
        }
        for &(at, (speed, power)) in wanted.values() {
            self.shop
                .with_machine(at, |machine| machine.set_regulation(speed, power));
        }
        self.regulators.applied = set;
    }

    /// 这一格调节器眼下的情况；那里不是调节器为 `None`。
    pub fn regulation_view(&self, pos: BlockPos) -> Option<RegulationView> {
        if !self.regulators.has(pos) {
            return None;
        }
        let process = self.regulators.seen.get(&pos).copied();
        let effect = process
            .zip(self.regulators.knobs(pos))
            .map(|(p, k)| judge(p, k));
        Some(RegulationView { process, effect })
    }
}
