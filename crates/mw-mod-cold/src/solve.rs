//! 世界变化和重算。

use crate::{ColdKind, ColdSite, Line, CATALOG, SLICE_MS};
use mw_cold::{solve, Cell, Grade, Load, Pipe, Short, Source};
use mw_machine::{Diagnosis, Factory};
use mw_world::{BlockAccess, BlockPos, World, WorldEvent};
use std::collections::BTreeMap;

/// 一台机器上次分到的冷量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColdReading {
    /// 要哪一档。
    pub grade: Grade,
    /// 每秒要多少。
    pub demand: u64,
    /// 占需求的千分比。
    pub permille: u16,
    /// 不足的原因。
    pub short: Option<Short>,
}

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

impl ColdSite {
    /// 处理世界变化。区块流出时沿用最后的样子。
    pub fn apply(&mut self, factory: &mut Factory, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => match self.parts.get(&new) {
                    Some(&part) => self.dirty |= self.pieces.insert(pos, part) != Some(part),
                    None if self.pieces.remove(&pos).is_some() => {
                        self.readings.remove(&pos);
                        self.dirty = true;
                        // 原地换成别的机器时，不能带着旧的冷量限制。
                        if let Some(id) = factory.machines.machine_at(pos) {
                            factory.plant.machine_mut(id).set_cold(1000);
                        }
                    }
                    None => {}
                },
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    let before = self.pieces.len();
                    let parts = &self.parts;
                    self.pieces.retain(|&p, &mut part| {
                        p.chunk() != at || world.block(p).and_then(|b| parts.get(&b)) == Some(&part)
                    });
                    self.dirty |= before != self.pieces.len();
                    if !chunk.present().any(|id| self.parts.contains_key(&id)) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        if let Some(&part) = self.parts.get(&id) {
                            let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                            self.dirty |= self.pieces.insert(pos, part) != Some(part);
                        }
                    }
                    self.relink(factory);
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    /// 到了新的时间片或布局变了就重算。
    pub fn tick(&mut self, factory: &mut Factory, now_ms: u64) {
        let slice = now_ms / SLICE_MS;
        if !self.dirty && slice == self.slice {
            return;
        }
        (self.slice, self.dirty) = (slice, false);
        let running = |pos| {
            let id = factory.machines.machine_at(pos);
            id.is_some_and(|id| factory.plant.machine(id).diagnose([]) == Diagnosis::Running)
        };
        self.readings = self.shares(running);
        self.relink(factory);
    }

    /// 把上次的结果告诉机器；机器晚于存档出现时靠它补上。
    pub fn relink(&self, factory: &mut Factory) {
        for (&pos, reading) in &self.readings {
            let Some(id) = factory.machines.machine_at(pos) else {
                continue;
            };
            if factory.plant.machine(id).cold() != reading.permille {
                factory.plant.machine_mut(id).set_cold(reading.permille);
            }
        }
    }

    fn pipes(&self, line: Line) -> BTreeMap<Cell, Pipe> {
        let pipe = |(&p, &part): (&BlockPos, &usize)| match CATALOG[part].1 {
            ColdKind::Pipe(on, pipe) if on == line => Some((cell(p), pipe)),
            _ => None,
        };
        self.pieces.iter().filter_map(pipe).collect()
    }

    /// 先分冷却水，再按制冷机组分到的水量分冷水和盐水。
    fn shares(&self, running: impl Fn(BlockPos) -> bool) -> BTreeMap<BlockPos, ColdReading> {
        let (mut sources, mut loads, mut at) = (Vec::new(), Vec::new(), Vec::new());
        let machines = || self.pieces.iter().map(|(&p, &part)| (p, CATALOG[part].1));
        for (pos, kind) in machines() {
            let (grade, demand, priority) = match kind {
                ColdKind::Tower(capacity) => {
                    if running(pos) {
                        let grade = Grade::CoolingWater;
                        sources.push(Source {
                            at: cell(pos),
                            grade,
                            capacity,
                        });
                    }
                    continue;
                }
                // 冷却水先保制冷机组。
                ColdKind::Chiller { water, .. } => (Grade::CoolingWater, water, 0),
                ColdKind::User {
                    grade: Grade::CoolingWater,
                    demand,
                    priority,
                } => (Grade::CoolingWater, demand, priority),
                _ => continue,
            };
            loads.push(Load {
                at: cell(pos),
                grade,
                demand,
                priority,
            });
            at.push(pos);
        }
        let mut out = BTreeMap::new();
        record(&mut out, &self.pipes(Line::Water), &sources, &loads, &at);

        for line in [Line::Cold, Line::Cryo] {
            let (mut sources, mut loads, mut at) = (Vec::new(), Vec::new(), Vec::new());
            for (pos, kind) in machines() {
                match kind {
                    ColdKind::Chiller {
                        grade, capacity, ..
                    } if Line::of(grade) == line && running(pos) => {
                        let water = out.get(&pos).map_or(0, |r: &ColdReading| r.permille);
                        let capacity = capacity * u64::from(water) / 1000;
                        sources.push(Source {
                            at: cell(pos),
                            grade,
                            capacity,
                        });
                    }
                    _ => {
                        if let Some((grade, demand, priority)) = wanted(kind) {
                            if Line::of(grade) == line {
                                loads.push(Load {
                                    at: cell(pos),
                                    grade,
                                    demand,
                                    priority,
                                });
                                at.push(pos);
                            }
                        }
                    }
                }
            }
            record(&mut out, &self.pipes(line), &sources, &loads, &at);
        }
        out
    }
}

/// 出冷以外的件要什么冷量：档位、每秒多少、优先级。电缆排在磁体之后。
pub(crate) fn wanted(kind: ColdKind) -> Option<(Grade, u64, u8)> {
    match kind {
        ColdKind::User {
            grade,
            demand,
            priority,
        } => Some((grade, demand, priority)),
        ColdKind::Cable { grade, demand, .. } => Some((grade, demand, 1)),
        _ => None,
    }
}

fn record(
    out: &mut BTreeMap<BlockPos, ColdReading>,
    pipes: &BTreeMap<Cell, Pipe>,
    sources: &[Source],
    loads: &[Load],
    at: &[BlockPos],
) {
    let solved = solve(pipes, sources, loads);
    for ((load, supply), &pos) in loads.iter().zip(&solved.loads).zip(at) {
        let reading = ColdReading {
            grade: load.grade,
            demand: load.demand,
            permille: supply.permille,
            short: supply.short,
        };
        out.insert(pos, reading);
    }
}
