//! 走一趟：备料、选车、查路、算吊装，按游戏时间推进到交货。

use crate::depot::{Delivery, Depot, Run, Stall, Yard};
use crate::job::{CRADLE, JOBS};
use crate::{check, lift, split, travel_secs, Carrier, Crane, LiftRefusal, Mode, Pos};

/// 运载工具物品键，和它们的能力。先试排在前面的。
pub const CARRIERS: [(&str, Carrier); 3] = [
    ("haul_flatbed", carrier(Mode::Road, 8, 60, 12, 3, 120)),
    (
        "haul_flatbed_heavy",
        carrier(Mode::Road, 10, 120, 30, 5, 60),
    ),
    ("haul_barge", carrier(Mode::Water, 12, 200, 0, 0, 90)),
];

const fn carrier(mode: Mode, len: u32, cap: u32, tare: u32, turn: u32, speed: u32) -> Carrier {
    Carrier {
        mode,
        deck_length: len,
        deck_height: 1,
        capacity: cap,
        tare,
        turn_radius: turn,
        blocks_per_min: speed,
    }
}

/// 小吊机和大吊机。
pub const CRANES: [Crane; 2] = [
    Crane {
        max_tonnes: 30,
        moment: 240,
        footing: 2,
        reach: 10,
    },
    Crane {
        max_tonnes: 100,
        moment: 1000,
        footing: 3,
        reach: 16,
    },
];

/// 吊一段要的秒数。
const LIFT_SECS: u64 = 30;
/// 预拼胎架要在就位座这么多格以内。
const JIG_REACH: u64 = 8;

/// 发运场的货口，由接线方实现。
pub trait YardIo {
    /// 发运场进货格里 `key` 有几件。
    fn stock(&mut self, yard: Pos, key: &str) -> u32;
    /// 从发运场取走。
    fn take(&mut self, yard: Pos, key: &str, n: u32);
    /// 放进就位座的出货格，放得下全部才放。
    fn deliver(&mut self, pad: Pos, items: &[(&str, u32)]) -> bool;
}

fn flat(a: Pos, b: Pos) -> u64 {
    a[0].abs_diff(b[0]).max(a[2].abs_diff(b[2]))
}

impl Depot {
    /// 就位点两侧够得着的吊机，挑起重量最大的一台或两台。返回是否抬吊。
    fn rig(&self, pad: Pos, tonnes: u32) -> Result<bool, LiftRefusal> {
        let mut near: Vec<(Crane, u32)> = self
            .cranes
            .iter()
            .map(|(&at, &kind)| {
                let d = u32::try_from(flat(at, pad)).unwrap_or(u32::MAX);
                (CRANES[usize::from(kind)], d)
            })
            .filter(|&(c, d)| c.capacity_at(d) > 0)
            .collect();
        near.sort_by_key(|&(c, d)| std::cmp::Reverse(c.capacity_at(d)));
        let Some(&first) = near.first() else {
            return Err(LiftRefusal::NoCrane);
        };
        match lift(tonnes, &[first]) {
            Ok(_) => Ok(false),
            Err(one) => match near.get(1) {
                Some(&second) => lift(tonnes, &[first, second]).map(|_| true),
                None => Err(one),
            },
        }
    }

    /// 为 `yard` 找一趟能走的：就近的就位座，手头的车挨个试。
    fn plan(&self, at: Pos, yard: Yard, io: &mut dyn YardIo) -> Result<Run, Stall> {
        let job = &JOBS[usize::from(yard.job)];
        for &(key, n) in job.inputs {
            if io.stock(at, key) < n {
                return Err(Stall::Material(key));
            }
        }
        let parts = u32::from(yard.parts);
        let assembly = split(job.piece, parts).ok_or(Stall::NoCarrier)?;
        if parts > 1 && io.stock(at, CRADLE) < parts {
            return Err(Stall::NoCradle(parts));
        }
        let held: Vec<usize> = (0..CARRIERS.len())
            .filter(|&i| io.stock(at, CARRIERS[i].0) > 0)
            .collect();
        if held.is_empty() {
            return Err(Stall::NoCarrier);
        }
        let mut pads: Vec<Pos> = self.pads.iter().copied().collect();
        pads.sort_by_key(|&p| (flat(at, p), p));
        let mut why = Stall::NoRoute;
        for &i in &held {
            let carrier = CARRIERS[i].1;
            let found = pads
                .iter()
                .find_map(|&p| Some((p, self.grid.route(at, p, carrier.mode)?)));
            let Some((pad, route)) = found else {
                continue;
            };
            if let Err(b) = check(assembly.part, carrier, &route.legs) {
                why = Stall::Blocked(b, b.leg.map(|l| route.cells[l]));
                continue;
            }
            let tandem = self.rig(pad, assembly.part.tonnes).map_err(Stall::Lift)?;
            if parts > 1 {
                let near = |j: &&Pos| flat(**j, pad) <= JIG_REACH;
                let have = self.jigs.iter().filter(near).count() as u32;
                if have < assembly.stations {
                    return Err(Stall::NoJig(assembly.stations, have));
                }
            }
            if self
                .yards
                .values()
                .any(|y| y.run.is_some_and(|r| r.pad == pad))
            {
                return Err(Stall::PadBusy);
            }
            let trip = travel_secs(carrier, &route.legs).unwrap_or(0);
            // 每段去一趟、空车回一趟，再加起吊和现场拼缝。
            let secs = u64::from(parts) * (trip * 2 + LIFT_SECS) + assembly.secs;
            let run = Run {
                pad,
                job: yard.job,
                parts,
                elapsed: 0,
                total: secs * 1000,
                water: carrier.mode == Mode::Water,
                tandem,
            };
            return Ok(run);
        }
        Err(why)
    }

    /// 按游戏时间推进。备料查路每满一秒一次。
    pub fn advance(&mut self, ms: u64, io: &mut dyn YardIo) {
        let mut left = ms.saturating_add(self.rest);
        while left >= 1000 {
            left -= 1000;
            self.second(io);
        }
        self.rest = left;
    }

    fn second(&mut self, io: &mut dyn YardIo) {
        let yards: Vec<Pos> = self.yards.keys().copied().collect();
        for at in yards {
            let mut yard = self.yards[&at];
            match yard.run {
                Some(mut run) => {
                    run.elapsed = run.total.min(run.elapsed + 1000);
                    yard.run = Some(run);
                    yard.stall = None;
                    if run.elapsed >= run.total {
                        self.finish(&mut yard, run, io);
                    }
                }
                None => match self.plan(at, yard, io) {
                    Ok(run) => {
                        for &(key, n) in JOBS[usize::from(yard.job)].inputs {
                            io.take(at, key, n);
                        }
                        if run.parts > 1 {
                            io.take(at, CRADLE, run.parts);
                        }
                        yard.run = Some(run);
                        yard.stall = None;
                    }
                    Err(why) => yard.stall = Some(why),
                },
            }
            self.yards.insert(at, yard);
        }
    }

    fn finish(&mut self, yard: &mut Yard, run: Run, io: &mut dyn YardIo) {
        let job = &JOBS[usize::from(run.job)];
        let mut items = vec![job.output];
        if run.parts > 1 {
            items.push((CRADLE, run.parts));
        }
        if !self.pads.contains(&run.pad) || !io.deliver(run.pad, &items) {
            yard.stall = Some(Stall::OutputFull);
            return;
        }
        yard.run = None;
        self.done.push(Delivery {
            job: run.job,
            split: run.parts > 1,
            water: run.water,
            tandem: run.tandem,
        });
    }
}
