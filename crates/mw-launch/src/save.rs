//! 存档：小端字节，读回后逐项核对，坏档报错而不丢货。型号表不进存档，由宿主给。

use std::fmt;

use crate::pad::Pad;
use crate::{Flight, Launches, Model, Phase, Pos, Stock};

const VERSION: u8 = 2;
/// 没有值的刻数。
const NONE: u64 = u64::MAX;

/// 存档读不回来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError;

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("launch site save is damaged")
    }
}

impl std::error::Error for LoadError {}

impl Launches {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        word(&mut out, self.rest);
        word(&mut out, self.pads.len() as u64);
        for (at, pad) in &self.pads {
            mw_coord::put3(&mut out, *at);
            word(&mut out, pad.road.unwrap_or(NONE));
            out.extend([pad.ready, pad.hold, pad.go].map(u8::from));
            let (tag, kind, a, b) = match pad.phase {
                Phase::Empty => (0, 0, 0, 0),
                Phase::Roll { kind, left } => (1, kind, left, 0),
                Phase::Fuel { kind, cans, work } => (2, kind, cans, work),
                Phase::Count { kind, left } => (3, kind, left, 0),
                Phase::Climb { kind, left } => (4, kind, left, 0),
            };
            out.extend([tag, kind]);
            for n in [a, b, pad.back, pad.tank, pad.bay.len() as u64] {
                word(&mut out, n);
            }
            for (item, n) in &pad.bay {
                out.extend(item.to_le_bytes());
                word(&mut out, *n);
            }
        }
        word(&mut out, self.flights.len() as u64);
        for f in &self.flights {
            mw_coord::put3(&mut out, f.pad);
            out.extend([f.kind, u8::from(f.booster)]);
            word(&mut out, f.left);
        }
        out.push(self.orbit.modules);
        word(&mut out, self.orbit.power);
        word(&mut out, self.orbit.oxygen);
        out
    }

    /// 从字节读回；`models` 是现在的型号表。
    pub fn load(models: Vec<Model>, bytes: &[u8]) -> Result<Self, LoadError> {
        let mut r = Reader(bytes, models.len());
        let mut out = Self::new(models);
        r.fill(&mut out)
            .filter(|()| r.0.is_empty())
            .ok_or(LoadError)?;
        Ok(out)
    }
}

fn word(out: &mut Vec<u8>, n: u64) {
    out.extend(n.to_le_bytes());
}

/// 剩下的字节，和型号有几种。
struct Reader<'a>(&'a [u8], usize);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn word(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn pos(&mut self) -> Option<Pos> {
        mw_coord::take3(&mut self.0).ok()
    }

    fn flag(&mut self) -> Option<bool> {
        let [b] = self.take()?;
        (b < 2).then_some(b == 1)
    }

    fn known(&self, kind: u8) -> Option<u8> {
        (usize::from(kind) < self.1).then_some(kind)
    }

    fn fill(&mut self, out: &mut Launches) -> Option<()> {
        let [version] = self.take()?;
        if !matches!(version, 1 | VERSION) {
            return None;
        }
        out.rest = self.word()?;
        for _ in 0..self.word()? {
            let at = self.pos()?;
            let pad = self.pad()?;
            if out.pads.insert(at, pad).is_some() {
                return None;
            }
        }
        for _ in 0..self.word()? {
            let pad = self.pos()?;
            let [kind] = self.take()?;
            out.flights.push(Flight {
                pad,
                kind: self.known(kind)?,
                booster: self.flag()?,
                left: self.word()?,
            });
        }
        if version == VERSION {
            let [modules] = self.take()?;
            if modules > 15 {
                return None;
            }
            out.orbit = crate::Orbit {
                modules,
                power: self.word()?,
                oxygen: self.word()?,
            };
        }
        Some(())
    }

    fn pad(&mut self) -> Option<Pad> {
        let road = Some(self.word()?).filter(|n| *n != NONE);
        let (ready, hold, go) = (self.flag()?, self.flag()?, self.flag()?);
        let [tag, kind] = self.take()?;
        let (a, b) = (self.word()?, self.word()?);
        if tag > 0 {
            self.known(kind)?;
        }
        let phase = match tag {
            0 => Phase::Empty,
            1 => Phase::Roll { kind, left: a },
            2 => Phase::Fuel {
                kind,
                cans: a,
                work: b,
            },
            3 => Phase::Count { kind, left: a },
            4 => Phase::Climb { kind, left: a },
            _ => return None,
        };
        let (back, tank) = (self.word()?, self.word()?);
        let mut bay = Stock::new();
        for _ in 0..self.word()? {
            let item = u32::from_le_bytes(self.take()?);
            let n = self.word()?;
            if n == 0 || bay.insert(item, n).is_some() {
                return None;
            }
        }
        Some(Pad {
            road,
            ready,
            hold,
            go,
            phase,
            back,
            tank,
            bay,
        })
    }
}
