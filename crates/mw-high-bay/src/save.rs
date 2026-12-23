//! 存档：小端字节，读回后逐项核对，坏档报错而不丢货。

use std::collections::BTreeMap;
use std::fmt;

use crate::bay::{Bay, Bays, Cell, Spot, Stock};
use crate::crane::{Crane, Job};
use crate::{Pos, TICK_MS};

const VERSION: u8 = 1;

/// 存档读不回来。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadError;

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("high bay save is damaged")
    }
}

impl std::error::Error for LoadError {}

impl Bays {
    /// 存成字节。
    pub fn save(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        word(&mut out, self.rest);
        word(&mut out, self.bays.len() as u64);
        for (desk, bay) in &self.bays {
            pos(&mut out, *desk);
            out.extend([u8::from(bay.manned), u8::from(bay.powered)]);
            goods(&mut out, bay.order.map(|i| (i, 1)));
            stock(&mut out, &bay.inbound);
            stock(&mut out, &bay.outbound);
            word(&mut out, bay.cells.len() as u64);
            for (at, c) in &bay.cells {
                pos(&mut out, *at);
                spot(&mut out, c.spot);
                goods(&mut out, c.goods);
            }
            let c = &bay.crane;
            let (kind, cell, back) = match c.job {
                Job::Idle => (0, [0; 3], false),
                Job::Store { cell, back } => (1, cell, back),
                Job::Fetch { cell, back } => (2, cell, back),
            };
            out.extend([kind, u8::from(back)]);
            pos(&mut out, cell);
            goods(&mut out, c.load);
            spot(&mut out, c.spot);
            word(&mut out, c.total);
            word(&mut out, c.left);
        }
        out
    }

    /// 从字节读回。
    pub fn load(bytes: &[u8]) -> Result<Self, LoadError> {
        let mut r = Reader(bytes);
        let bays = r.bays().ok_or(LoadError)?;
        if r.0.is_empty() {
            Ok(bays)
        } else {
            Err(LoadError)
        }
    }
}

fn word(out: &mut Vec<u8>, n: u64) {
    out.extend(n.to_le_bytes());
}

fn pos(out: &mut Vec<u8>, at: Pos) {
    out.extend(at.iter().flat_map(|c| c.to_le_bytes()));
}

fn spot(out: &mut Vec<u8>, s: Spot) {
    out.extend(s.along.to_le_bytes());
    out.extend(s.up.to_le_bytes());
}

/// 件数 0 表示没有。
fn goods(out: &mut Vec<u8>, g: Option<(u32, u64)>) {
    let (item, n) = g.unwrap_or((0, 0));
    out.extend(item.to_le_bytes());
    word(out, n);
}

fn stock(out: &mut Vec<u8>, s: &Stock) {
    word(out, s.len() as u64);
    for (&item, &n) in s {
        goods(out, Some((item, n)));
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, tail) = self.0.split_first_chunk::<N>()?;
        self.0 = tail;
        Some(*head)
    }

    fn word(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.take()? {
            [0] => Some(false),
            [1] => Some(true),
            _ => None,
        }
    }

    fn pos(&mut self) -> Option<Pos> {
        let mut out = [0; 3];
        for c in &mut out {
            *c = i32::from_le_bytes(self.take()?);
        }
        Some(out)
    }

    fn spot(&mut self) -> Option<Spot> {
        Some(Spot {
            along: u32::from_le_bytes(self.take()?),
            up: u32::from_le_bytes(self.take()?),
        })
    }

    fn goods(&mut self) -> Option<Option<(u32, u64)>> {
        let item = u32::from_le_bytes(self.take()?);
        let n = self.word()?;
        Some(Some((item, n)).filter(|g| g.1 > 0))
    }

    fn stock(&mut self) -> Option<Stock> {
        let mut out = Stock::new();
        for _ in 0..self.word()? {
            let (item, n) = self.goods()??;
            if out.insert(item, n).is_some() {
                return None;
            }
        }
        Some(out)
    }

    fn bays(&mut self) -> Option<Bays> {
        if self.take()? != [VERSION] {
            return None;
        }
        let rest = self.word()?;
        let mut bays = BTreeMap::new();
        for _ in 0..self.word()? {
            let desk = self.pos()?;
            if rest >= TICK_MS || bays.insert(desk, self.bay()?).is_some() {
                return None;
            }
        }
        Some(Bays { bays, rest })
    }

    fn bay(&mut self) -> Option<Bay> {
        let manned = self.flag()?;
        let powered = self.flag()?;
        let order = self.goods()?.map(|g| g.0);
        let inbound = self.stock()?;
        let outbound = self.stock()?;
        let mut cells = BTreeMap::new();
        for _ in 0..self.word()? {
            let at = self.pos()?;
            let cell = Cell {
                spot: self.spot()?,
                goods: self.goods()?,
            };
            if cells.insert(at, cell).is_some() {
                return None;
            }
        }
        let [kind] = self.take()?;
        let back = self.flag()?;
        let cell = self.pos()?;
        let job = match kind {
            0 => Job::Idle,
            1 => Job::Store { cell, back },
            2 => Job::Fetch { cell, back },
            _ => return None,
        };
        let crane = Crane {
            job,
            load: self.goods()?,
            spot: self.spot()?,
            total: self.word()?,
            left: self.word()?,
        };
        Some(Bay {
            cells,
            inbound,
            outbound,
            order,
            manned,
            powered,
            crane,
        })
    }
}
