//! 存档：小端字节，读回后逐项核对，坏档报错而不丢货。

use std::collections::BTreeMap;
use std::fmt;

use crate::site::{Railway, Station};
use crate::station::{Equipment, Rules};
use crate::stock::{Car, Cargo, Loco, Wagon, MAX_CARS};
use crate::track::Rail;
use crate::train::{Phase, Train, UNIT};
use crate::Pos;

const VERSION: u8 = 3;

/// 存档读不回来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError;

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("railway save is damaged")
    }
}

impl std::error::Error for LoadError {}

fn word(out: &mut Vec<u8>, n: u64) {
    out.extend(n.to_le_bytes());
}

impl Railway {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        word(&mut out, self.clock);
        word(&mut out, self.rest);
        word(&mut out, self.track.cells().count() as u64);
        for (at, r) in self.track.cells() {
            mw_coord::put3(&mut out, at);
            let bits = u8::from(r.signal)
                | u8::from(r.siding) << 1
                | u8::from(r.wired) << 2
                | u8::from(r.bedded) << 3;
            out.push(bits);
        }
        word(&mut out, self.stations.len() as u64);
        for (at, s) in &self.stations {
            mw_coord::put3(&mut out, *at);
            out.extend(s.line.to_le_bytes());
            out.extend(s.slot.to_le_bytes());
            out.push(u8::from(s.full) | u8::from(s.priority) << 1);
            out.push(s.takes);
            out.extend(s.need.to_le_bytes());
        }
        word(&mut out, self.equipment.len() as u64);
        for (at, kind) in &self.equipment {
            mw_coord::put3(&mut out, *at);
            out.push(Equipment::ALL.iter().position(|e| e == kind).unwrap_or(0) as u8);
        }
        word(&mut out, self.substations.len() as u64);
        for (at, on) in &self.substations {
            mw_coord::put3(&mut out, *at);
            out.push(u8::from(*on));
        }
        word(&mut out, self.trains.len() as u64);
        for (home, t) in &self.trains {
            mw_coord::put3(&mut out, *home);
            write_train(&mut out, t);
        }
        out
    }

    /// 从字节读回。
    pub fn load(rules: Rules, bytes: &[u8]) -> Result<Self, LoadError> {
        let mut r = Reader(bytes);
        let out = r.railway(rules).ok_or(LoadError)?;
        if r.0.is_empty() {
            Ok(out)
        } else {
            Err(LoadError)
        }
    }
}

fn write_train(out: &mut Vec<u8>, t: &Train) {
    let loco = Loco::ALL.iter().position(|l| *l == t.loco).unwrap_or(0);
    out.extend([
        loco as u8,
        u8::from(t.phase == Phase::Running),
        u8::from(t.away),
        u8::from(t.unloading),
        u8::from(t.halted),
    ]);
    let counts = [
        t.head,
        t.reserved as u64,
        t.limit,
        t.waited,
        t.ash,
        t.last_departure,
        t.streak,
    ];
    for n in counts {
        word(out, n);
    }
    mw_coord::put3(out, t.goal);
    mw_coord::put3(out, t.dest);
    word(out, t.path.len() as u64);
    for &p in &t.path {
        mw_coord::put3(out, p);
    }
    out.push(t.cars.len() as u8);
    for car in &t.cars {
        out.push(Wagon::ALL.iter().position(|w| *w == car.wagon).unwrap_or(0) as u8);
        word(out, car.load.len() as u64);
        for (cargo, n) in &car.load {
            let (kind, id) = match cargo {
                Cargo::Item(i) => (0, *i),
                Cargo::Fluid(i) => (1, *i),
            };
            out.push(kind);
            out.extend(id.to_le_bytes());
            word(out, *n);
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn bytes<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }

    fn byte(&mut self) -> Option<u8> {
        self.bytes::<1>().map(|b| b[0])
    }

    fn word(&mut self) -> Option<u64> {
        self.bytes().map(u64::from_le_bytes)
    }

    /// 条数；比剩下的字节还多就是坏档。
    fn count(&mut self) -> Option<usize> {
        let n = usize::try_from(self.word()?).ok()?;
        (n <= self.0.len()).then_some(n)
    }

    fn pos(&mut self) -> Option<Pos> {
        mw_coord::take3(&mut self.0).ok()
    }

    fn railway(&mut self, rules: Rules) -> Option<Railway> {
        if self.byte()? != VERSION {
            return None;
        }
        let mut out = Railway::new(rules);
        out.clock = self.word()?;
        out.rest = self.word()?;
        for _ in 0..self.count()? {
            let at = self.pos()?;
            let bits = self.byte()?;
            let rail = Rail {
                signal: bits & 1 != 0,
                siding: bits & 2 != 0,
                wired: bits & 4 != 0,
                bedded: bits & 8 != 0,
            };
            out.track.set(at, rail);
        }
        for _ in 0..self.count()? {
            let at = self.pos()?;
            let line = u16::from_le_bytes(self.bytes()?);
            let slot = u16::from_le_bytes(self.bytes()?);
            let flags = self.byte()?;
            let takes = self.byte()?;
            let need = u16::from_le_bytes(self.bytes()?);
            if usize::from(takes) > Wagon::ALL.len() || need > crate::MAX_NEED {
                return None;
            }
            let station = Station {
                line,
                slot,
                full: flags & 1 != 0,
                priority: flags & 2 != 0,
                takes,
                need,
                stall: None,
            };
            out.stations.insert(at, station);
        }
        for _ in 0..self.count()? {
            let at = self.pos()?;
            let kind = *Equipment::ALL.get(usize::from(self.byte()?))?;
            out.equipment.insert(at, kind);
        }
        for _ in 0..self.count()? {
            let at = self.pos()?;
            let on = self.byte()? != 0;
            out.substations.insert(at, on);
        }
        for _ in 0..self.count()? {
            let home = self.pos()?;
            let train = self.train()?;
            out.trains.insert(home, train);
        }
        out.track.settle();
        Some(out)
    }

    fn train(&mut self) -> Option<Train> {
        let loco = *Loco::ALL.get(usize::from(self.byte()?))?;
        let phase = if self.byte()? != 0 {
            Phase::Running
        } else {
            Phase::Dwell
        };
        let away = self.byte()? != 0;
        let unloading = self.byte()? != 0;
        let halted = self.byte()? != 0;
        let head = self.word()?;
        let reserved = usize::try_from(self.word()?).ok()?;
        let (limit, waited, ash) = (self.word()?, self.word()?, self.word()?);
        let (last_departure, streak) = (self.word()?, self.word()?);
        let goal = self.pos()?;
        let dest = self.pos()?;
        let mut path = Vec::new();
        for _ in 0..self.count()? {
            path.push(self.pos()?);
        }
        if reserved >= path.len() || head > reserved as u64 * UNIT {
            return None;
        }
        let cars = usize::from(self.byte()?);
        if cars > MAX_CARS {
            return None;
        }
        let cars = (0..cars).map(|_| self.car()).collect::<Option<_>>()?;
        Some(Train {
            loco,
            cars,
            phase,
            away,
            path,
            head,
            reserved,
            goal,
            limit,
            waited,
            ash,
            unloading,
            last_departure,
            streak,
            halted,
            dest,
        })
    }

    fn car(&mut self) -> Option<Car> {
        let wagon = *Wagon::ALL.get(usize::from(self.byte()?))?;
        let mut load = BTreeMap::new();
        for _ in 0..self.count()? {
            let kind = self.byte()?;
            let id = u32::from_le_bytes(self.bytes()?);
            let cargo = match kind {
                0 => Cargo::Item(id),
                1 => Cargo::Fluid(id),
                _ => return None,
            };
            load.insert(cargo, self.word()?);
        }
        Some(Car { wagon, load })
    }
}
