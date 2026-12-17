//! A finite set of portable pipes. The world chooses a connected route;
//! the engine owns the physical stock, pipe contents and break drops.

mod checkpoint;
mod flow;

use serde::{Deserialize, Serialize};

pub type Cell = [i32; 3];
pub const PACKET: u32 = 4;
pub const SINK_CAPACITY: u32 = 64;
pub const INITIAL_CARGO: u32 = 256;
const OPEN: usize = 13;
const SEALED: usize = 8;
const COUNT: usize = OPEN + SEALED;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Open,
    Sealed,
}

impl Kind {
    /// Service time for a single packet of at most PACKET items.
    pub fn duration_ms(self) -> u32 {
        match self {
            Self::Open => 1_000,
            Self::Sealed => 500,
        }
    }

    pub fn rate(self) -> u32 {
        PACKET * 1_000 / self.duration_ms()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
enum Location {
    Installed(Cell),
    Ground(Cell),
    Carried,
}

// A physical casing exists in exactly one location, including while packed.
// A loaded open drop releases its contents as loose cargo on collection.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pipe {
    kind: Kind,
    location: Location,
    cargo: u32,
    elapsed_ms: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    version: u32,
    now_ms: u64,
    source: u32,
    sink: u32,
    loose: u32,
    parts: [Pipe; COUNT],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Freight(Ledger);

impl Default for Freight {
    fn default() -> Self {
        Self::new()
    }
}

impl Freight {
    /// Five connected open pipes and eight spares of each kind. The first
    /// intake occurs when the caller submits a route, even at time zero.
    pub fn new() -> Self {
        Self(Ledger {
            version: 1,
            now_ms: 0,
            source: INITIAL_CARGO,
            sink: 0,
            loose: 0,
            parts: std::array::from_fn(|index| Pipe {
                kind: if index < OPEN {
                    Kind::Open
                } else {
                    Kind::Sealed
                },
                location: if index < 5 {
                    Location::Installed([index as i32 - 2, 0, 0])
                } else {
                    Location::Carried
                },
                cargo: 0,
                elapsed_ms: 0,
            }),
        })
    }

    pub fn now_ms(&self) -> u64 {
        self.0.now_ms
    }

    pub fn source(&self) -> u32 {
        self.0.source
    }

    pub fn sink(&self) -> u32 {
        self.0.sink
    }

    pub fn loose(&self) -> u32 {
        self.0.loose
    }

    /// Counts both empty and packed spares.
    pub fn spares(&self, kind: Kind) -> u32 {
        self.0
            .parts
            .iter()
            .filter(|p| p.kind == kind && p.location == Location::Carried)
            .count() as u32
    }

    pub fn packed(&self) -> u32 {
        self.0
            .parts
            .iter()
            .filter(|p| p.location == Location::Carried)
            .map(|p| p.cargo)
            .sum()
    }

    /// Installed cells, type, payload and elapsed service time in milliseconds.
    pub fn pipes(&self) -> impl Iterator<Item = (Cell, Kind, u32, u32)> + '_ {
        self.0.parts.iter().filter_map(|p| match p.location {
            Location::Installed(cell) => Some((cell, p.kind, p.cargo, p.elapsed_ms)),
            _ => None,
        })
    }

    /// Each entry represents one dropped pipe. Its payload is loose on an
    /// open drop, or packed into the dropped casing on a sealed drop.
    pub fn drops(&self) -> impl Iterator<Item = (Cell, Kind, u32)> + '_ {
        self.0.parts.iter().filter_map(|p| match p.location {
            Location::Ground(cell) => Some((cell, p.kind, p.cargo)),
            _ => None,
        })
    }

    pub fn remove(&mut self, cell: Cell) -> Result<(), String> {
        let pipe = self
            .0
            .parts
            .iter_mut()
            .find(|p| p.location == Location::Installed(cell))
            .ok_or("这里没有管道")?;
        pipe.location = Location::Ground(cell);
        if pipe.kind == Kind::Open {
            pipe.elapsed_ms = 0;
        }
        Ok(())
    }

    pub fn pickup(&mut self, cell: Cell) -> bool {
        let Some(pipe) = self
            .0
            .parts
            .iter_mut()
            .find(|p| p.location == Location::Ground(cell))
        else {
            return false;
        };
        pipe.location = Location::Carried;
        if pipe.kind == Kind::Open {
            self.0.loose += std::mem::take(&mut pipe.cargo);
        }
        true
    }

    pub fn place(&mut self, cell: Cell, kind: Kind) -> Result<(), String> {
        if self
            .0
            .parts
            .iter()
            .any(|p| p.location == Location::Installed(cell))
        {
            return Err("已有管道".into());
        }
        if self
            .0
            .parts
            .iter()
            .any(|p| p.location == Location::Ground(cell))
        {
            return Err("请先拾取掉落物".into());
        }
        // Prefer a packed pipe, then use stable casing order for ties.
        let pipe = self
            .0
            .parts
            .iter_mut()
            .filter(|p| p.kind == kind && p.location == Location::Carried)
            .min_by_key(|p| p.cargo == 0)
            .ok_or("没有这种备用管道")?;
        pipe.location = Location::Installed(cell);
        Ok(())
    }

    pub fn unload(&mut self) -> u32 {
        let count = std::mem::take(&mut self.0.sink);
        self.0.loose += count;
        count
    }

    pub fn feed(&mut self) -> u32 {
        let count = std::mem::take(&mut self.0.loose);
        self.0.source += count;
        count
    }
}
