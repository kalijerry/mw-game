//! 存档：小端字节；读不出时报错而不是丢在途的件。

use std::fmt;

use crate::depot::{Depot, Run, Yard};
use crate::grid::Cell;
use crate::job::JOBS;
use crate::{Mode, Pos};

const VERSION: u8 = 1;

/// 存档读不回来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError;

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("heavy haul save is damaged")
    }
}

impl std::error::Error for LoadError {}

fn word(out: &mut Vec<u8>, n: u64) {
    out.extend(n.to_le_bytes());
}

fn pos(out: &mut Vec<u8>, p: Pos) {
    for c in p {
        out.extend(c.to_le_bytes());
    }
}

/// `None` 记成全一。
fn opt(out: &mut Vec<u8>, n: Option<u32>) {
    word(out, n.map_or(u64::MAX, u64::from));
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn word(&mut self) -> Result<u64, LoadError> {
        let (head, rest) = self.0.split_first_chunk::<8>().ok_or(LoadError)?;
        self.0 = rest;
        Ok(u64::from_le_bytes(*head))
    }

    fn pos(&mut self) -> Result<Pos, LoadError> {
        Ok([
            self.word()? as i64,
            self.word()? as i64,
            self.word()? as i64,
        ])
    }

    fn opt(&mut self) -> Result<Option<u32>, LoadError> {
        let n = self.word()?;
        Ok(u32::try_from(n).ok())
    }

    /// 个数不会比剩下的字节还多。
    fn count(&mut self) -> Result<u64, LoadError> {
        let n = self.word()?;
        (n <= self.0.len() as u64).then_some(n).ok_or(LoadError)
    }
}

impl Depot {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        word(&mut out, self.rest);
        word(&mut out, self.grid.cells.len() as u64);
        for (&at, c) in &self.grid.cells {
            pos(&mut out, at);
            word(&mut out, u64::from(c.mode == Mode::Water));
            opt(&mut out, c.clearance);
            opt(&mut out, c.bridge);
        }
        for set in [&self.pads, &self.jigs] {
            word(&mut out, set.len() as u64);
            for &at in set {
                pos(&mut out, at);
            }
        }
        word(&mut out, self.cranes.len() as u64);
        for (&at, &kind) in &self.cranes {
            pos(&mut out, at);
            word(&mut out, u64::from(kind));
        }
        word(&mut out, self.yards.len() as u64);
        for (&at, y) in &self.yards {
            pos(&mut out, at);
            word(&mut out, u64::from(y.job));
            word(&mut out, u64::from(y.parts));
            word(&mut out, u64::from(y.run.is_some()));
            if let Some(r) = y.run {
                pos(&mut out, r.pad);
                for n in [r.job.into(), r.parts.into(), r.elapsed, r.total] {
                    word(&mut out, n);
                }
                word(&mut out, u64::from(r.water) | u64::from(r.tandem) << 1);
            }
        }
        out
    }

    /// 从字节读回。
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        let (&version, rest) = bytes.split_first().ok_or(LoadError)?;
        if version != VERSION {
            return Err(LoadError);
        }
        let mut r = Reader(rest);
        let mut depot = Depot {
            rest: r.word()?,
            ..Depot::default()
        };
        for _ in 0..r.count()? {
            let at = r.pos()?;
            let water = r.word()? == 1;
            let cell = Cell {
                mode: if water { Mode::Water } else { Mode::Road },
                clearance: r.opt()?,
                bridge: r.opt()?,
            };
            depot.grid.set(at, Some(cell));
        }
        for _ in 0..r.count()? {
            depot.add_pad(r.pos()?);
        }
        for _ in 0..r.count()? {
            depot.add_jig(r.pos()?);
        }
        for _ in 0..r.count()? {
            let at = r.pos()?;
            depot.add_crane(at, r.word()? as u8);
        }
        let job = |n: u64| {
            let n = u8::try_from(n).map_err(|_| LoadError)?;
            (usize::from(n) < JOBS.len()).then_some(n).ok_or(LoadError)
        };
        for _ in 0..r.count()? {
            let at = r.pos()?;
            let mut yard = Yard {
                job: job(r.word()?)?,
                parts: r.word()?.clamp(1, 8) as u8,
                ..Yard::default()
            };
            if r.word()? == 1 {
                let pad = r.pos()?;
                let run_job = job(r.word()?)?;
                let parts = r.word()?.clamp(1, 8) as u32;
                let (elapsed, total, flags) = (r.word()?, r.word()?, r.word()?);
                yard.run = Some(Run {
                    pad,
                    job: run_job,
                    parts,
                    elapsed,
                    total,
                    water: flags & 1 != 0,
                    tandem: flags & 2 != 0,
                });
            }
            depot.yards.insert(at, yard);
        }
        r.0.is_empty().then_some(depot).ok_or(LoadError)
    }
}

impl Depot {
    /// 全部登记过的位置，区块载入时要核对。
    pub fn positions(&self) -> impl Iterator<Item = Pos> + '_ {
        let cells = self.grid.cells.keys().chain(&self.pads).chain(&self.jigs);
        cells
            .chain(self.cranes.keys())
            .chain(self.yards.keys())
            .copied()
    }
}
