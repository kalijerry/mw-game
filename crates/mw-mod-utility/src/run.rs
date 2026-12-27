//! 世界变化，和每个游戏秒搬一次。

use crate::{class_of, Class, Part, Reading, UtilitySite, CATALOG, SLICE_MS};
use mw_machine::Factory;
use mw_utility_net::{solve, Cell, Holder, Inlet, Outlet, Pipe};
use mw_world::{BlockAccess, BlockPos, World, WorldEvent};
use std::collections::BTreeMap;

fn cell(p: BlockPos) -> Cell {
    [p.x, p.y, p.z]
}

fn ml(n: u64) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// 一个站的某个罐现在有什么、还能装多少。
fn peek(factory: &Factory, pos: BlockPos, output: bool) -> Option<(Option<(u32, u32)>, u32)> {
    let id = factory.machines.machine_at(pos)?;
    let tank = factory.machine_tank(id, output, 0)?;
    let tank = tank.read().unwrap_or_else(|e| e.into_inner());
    Some((tank.contents(), tank.space()))
}

fn drain(factory: &Factory, pos: BlockPos, n: u64) {
    let tank = factory.machines.machine_at(pos);
    if let Some(tank) = tank.and_then(|id| factory.machine_tank(id, false, 0)) {
        tank.write().unwrap_or_else(|e| e.into_inner()).drain(ml(n));
    }
}

/// 灌进去，返回实际装下的量。
fn fill(factory: &Factory, pos: BlockPos, output: bool, fluid: u32, n: u64) -> u64 {
    let tank = factory.machines.machine_at(pos);
    let Some(tank) = tank.and_then(|id| factory.machine_tank(id, output, 0)) else {
        return 0;
    };
    let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
    u64::from(tank.fill(fluid, ml(n)).unwrap_or(0))
}

struct Stations {
    inlets: Vec<Inlet>,
    outlets: Vec<Outlet>,
    holders: Vec<Holder>,
    at: [Vec<BlockPos>; 3],
}

impl UtilitySite {
    /// 处理世界变化。区块流出时沿用最后的样子。
    pub fn apply(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, new, .. } => match self.parts.get(&new) {
                    Some(&part) => {
                        self.pieces.insert(pos, part);
                    }
                    None => self.forget(pos),
                },
                WorldEvent::ChunkLoaded(at) => {
                    let Some(chunk) = world.chunk(at) else {
                        continue;
                    };
                    let parts = &self.parts;
                    let gone: Vec<BlockPos> = self
                        .pieces
                        .iter()
                        .filter(|(&p, &part)| {
                            p.chunk() == at
                                && world.block(p).and_then(|b| parts.get(&b)) != Some(&part)
                        })
                        .map(|(&p, _)| p)
                        .collect();
                    for pos in gone {
                        self.forget(pos);
                    }
                    if !chunk.present().any(|id| self.parts.contains_key(&id)) {
                        continue;
                    }
                    for (p, id) in chunk.iter() {
                        if let Some(&part) = self.parts.get(&id) {
                            let pos = at.origin().offset([p.x, p.y, p.z].map(i32::from));
                            self.pieces.insert(pos, part);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }

    fn forget(&mut self, pos: BlockPos) {
        if self.pieces.remove(&pos).is_some() {
            self.priority.remove(&pos);
            self.readings.remove(&pos);
        }
    }

    fn stations(&self, factory: &Factory) -> Stations {
        let mut s = Stations {
            inlets: Vec::new(),
            outlets: Vec::new(),
            holders: Vec::new(),
            at: Default::default(),
        };
        for (&pos, &part) in &self.pieces {
            let (at, part) = (cell(pos), CATALOG[part].1);
            let output = part == Part::Outlet;
            let Some((held, space)) = peek(factory, pos, output) else {
                continue;
            };
            let (fluid, amount) = (held.map(|h| h.0), u64::from(held.map_or(0, |h| h.1)));
            match part {
                Part::Inlet => {
                    s.inlets.push(Inlet {
                        at,
                        fluid: fluid.unwrap_or(0),
                        ml: amount,
                    });
                    s.at[0].push(pos);
                }
                Part::Outlet => {
                    s.outlets.push(Outlet {
                        at,
                        holds: fluid,
                        space: u64::from(space),
                        priority: self.priority(pos),
                    });
                    s.at[1].push(pos);
                }
                Part::Holder => {
                    s.holders.push(Holder {
                        at,
                        fluid,
                        stored: amount,
                        capacity: amount + u64::from(space),
                    });
                    s.at[2].push(pos);
                }
                Part::Pipe(_) => {}
            }
        }
        s
    }

    /// 到了新的游戏秒就搬一次。`name` 把流体编号换成键。
    pub fn tick<'a>(
        &mut self,
        factory: &Factory,
        now_ms: u64,
        name: impl Fn(u32) -> Option<&'a str>,
    ) {
        let slice = now_ms / SLICE_MS;
        if slice == self.slice || self.pieces.is_empty() {
            return;
        }
        self.slice = slice;
        let pipes: BTreeMap<Cell, Pipe> = self
            .pieces
            .iter()
            .filter_map(|(&p, &part)| match CATALOG[part].1 {
                Part::Pipe(pipe) => Some((cell(p), pipe)),
                _ => None,
            })
            .collect();
        let s = self.stations(factory);
        let class = |id| name(id).and_then(class_of);
        let flow = solve(&pipes, class, &s.inlets, &s.outlets, &s.holders);
        self.readings.clear();
        let coal = self.ledger.coal();
        for (i, &pos) in s.at[0].iter().enumerate() {
            drain(factory, pos, flow.taken[i]);
            let reading = Reading {
                moved: flow.taken[i],
                fluid: s.inlets.get(i).filter(|x| x.ml > 0).map(|x| x.fluid),
                ..Reading::default()
            };
            self.readings.insert(pos, reading);
        }
        for (i, &pos) in s.at[1].iter().enumerate() {
            let (given, fluid, short) = flow.given[i];
            let moved = fluid.map_or(0, |f| fill(factory, pos, true, f, given));
            let reading = Reading {
                moved,
                fluid,
                short,
                lost: 0,
            };
            self.readings.insert(pos, reading);
            if let Some(key) = fluid.and_then(&name).filter(|_| moved > 0) {
                self.ledger.account(key).delivered += moved;
                self.milestones.extend(match class_of(key) {
                    Some(Class::HighSteam) => Some("high_steam"),
                    Some(Class::Steam) => Some("steam"),
                    Some(Class::HotWater) => Some("hot_water"),
                    Some(Class::Gas) => Some("gas"),
                    Some(Class::Air) => Some("air"),
                    None => None,
                });
            }
        }
        for (i, &pos) in s.at[2].iter().enumerate() {
            self.settle_holder(
                factory,
                pos,
                &s.holders[i],
                flow.stored[i],
                flow.vented[i],
                &name,
            );
        }
        for net in &flow.nets {
            if let Some(key) = net.fluid.and_then(&name).filter(|_| net.lost > 0) {
                self.ledger.account(key).lost += net.lost;
            }
        }
        for (mark, at) in [("coal_64", 64), ("coal_512", 512)] {
            if coal < at && self.ledger.coal() >= at {
                self.milestones.push(mark);
            }
        }
    }

    /// 把气柜的罐改到这一秒结束时的样子；放空的部分推进出罐，出罐装不下的留在柜里。
    fn settle_holder<'a>(
        &mut self,
        factory: &Factory,
        pos: BlockPos,
        before: &Holder,
        (stored, fluid): (u64, Option<u32>),
        vented: u64,
        name: &impl Fn(u32) -> Option<&'a str>,
    ) {
        let Some(fluid) = fluid.or(before.fluid) else {
            return;
        };
        let out = if vented > 0 {
            fill(factory, pos, true, fluid, vented)
        } else {
            0
        };
        let now = stored + vented - out;
        if now > before.stored {
            fill(factory, pos, false, fluid, now - before.stored);
        } else {
            drain(factory, pos, before.stored - now);
        }
        let reading = Reading {
            moved: now.abs_diff(before.stored),
            fluid: (now > 0).then_some(fluid),
            ..Reading::default()
        };
        self.readings.insert(pos, reading);
        if now * 2 >= before.capacity && before.stored * 2 < before.capacity {
            self.milestones.push("holder_half");
        }
        if out > 0 {
            self.milestones.push("vented");
            if let Some(key) = name(fluid) {
                self.ledger.account(key).vented += out;
            }
        }
    }
}
