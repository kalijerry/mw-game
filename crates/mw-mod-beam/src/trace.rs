//! 从离子源沿着方块追到终端。

use std::collections::BTreeMap;

use mw_beam::{shared, transport, Fault, Particle, Piece, Reject, Terminal};
use mw_world::BlockPos;

use crate::{BeamSite, Cell};

/// 一段路最多追多少格。
pub const MAX_LENGTH: usize = 256;
/// 泵组和配电柜最远离多少格还够得着（三轴各自不超过这个数）。
const REACH: u64 = 2;
/// 水平的四个方向。
const DIRS: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

/// 终端收不到束的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// 没有任何离子源的束线通到这里。
    NoLine,
    /// 储存环接不通。
    Ring(Fault),
    /// 束到了，但这个终端用不上。
    Beam(Reject),
}

/// 一个终端收到的束：分时以后的千分比，或者收不到的原因。
pub type Status = Result<u32, Why>;

#[derive(Clone, Copy)]
enum Stop {
    End(BlockPos, Terminal),
    /// 走到岔口：位置和进来时的前进方向。
    Junction(BlockPos, [i32; 3]),
    Nothing,
}

fn back(d: [i32; 3]) -> [i32; 3] {
    [-d[0], -d[1], -d[2]]
}

impl BeamSite {
    fn near(&self, at: BlockPos, kind: Cell) -> bool {
        self.cells.iter().any(|(p, &c)| {
            c == kind
                && p.x.abs_diff(at.x) <= REACH
                && p.y.abs_diff(at.y) <= REACH
                && p.z.abs_diff(at.z) <= REACH
        })
    }

    fn beamline(&self, at: BlockPos) -> bool {
        !matches!(self.cells.get(&at), None | Some(Cell::Pump | Cell::Power))
    }

    /// 从 `from` 朝 `dir` 一直走到终端、岔口或断头。
    fn walk(&self, mut at: BlockPos, mut dir: [i32; 3], pieces: &mut Vec<Piece>) -> Stop {
        for _ in 0..MAX_LENGTH {
            at = at.offset(dir);
            let Some(&cell) = self.cells.get(&at) else {
                break;
            };
            let powered = |k| self.near(at, k);
            pieces.push(match cell {
                Cell::Pipe => Piece::Pipe,
                Cell::Cavity if powered(Cell::Pump) && powered(Cell::Power) => Piece::Cavity,
                Cell::Quad if powered(Cell::Power) => Piece::Quad,
                Cell::Cavity | Cell::Quad => Piece::Pipe,
                Cell::Bend(tier) if powered(Cell::Power) => {
                    // 左右两边恰好一边接着束线才拐得过去。
                    let turns = DIRS.iter().filter(|&&d| d != dir && d != back(dir));
                    let open: Vec<_> = turns.filter(|&&d| self.beamline(at.offset(d))).collect();
                    let [&turn] = open[..] else {
                        break;
                    };
                    dir = turn;
                    Piece::Bend(tier)
                }
                Cell::Junction => return Stop::Junction(at, dir),
                Cell::End(terminal) => return Stop::End(at, terminal),
                _ => break,
            });
        }
        Stop::Nothing
    }

    /// 每个终端此刻收到什么。
    pub fn status(&self) -> BTreeMap<BlockPos, Status> {
        let mut out: BTreeMap<BlockPos, Status> = self
            .terminals()
            .into_iter()
            .map(|p| (p, Err(Why::NoLine)))
            .collect();
        for (&source, &cell) in &self.cells {
            let particle = match cell {
                Cell::ProtonSource => Particle::Proton,
                Cell::ElectronSource => Particle::Electron,
                _ => continue,
            };
            for (pos, status) in self.trace_source(source, particle) {
                // 几个源喂到同一个终端时，取用得上的那个。
                let best = out.entry(pos).or_insert(Err(Why::NoLine));
                let better = match (status, *best) {
                    (Ok(new), Ok(old)) => new > old,
                    (Ok(_), Err(_)) => true,
                    (Err(_), old) => old == Err(Why::NoLine),
                };
                if better {
                    *best = status;
                }
            }
        }
        out
    }

    fn trace_source(&self, source: BlockPos, particle: Particle) -> Vec<(BlockPos, Status)> {
        let Some(&dir) = DIRS.iter().find(|&&d| self.beamline(source.offset(d))) else {
            return Vec::new();
        };
        let mut injector = Vec::new();
        let mut ring = Vec::new();
        let mut branches = Vec::new();
        match self.walk(source, dir, &mut injector) {
            Stop::End(at, terminal) => branches.push((at, terminal, Vec::new())),
            Stop::Junction(junction, into) => {
                let mut taken = vec![back(into)];
                match self.walk(junction, into, &mut ring) {
                    Stop::Junction(at, returning) if at == junction => {
                        taken.extend([into, back(returning)]);
                    }
                    _ => ring.clear(),
                }
                for &d in DIRS.iter().filter(|d| !taken.contains(d)) {
                    let mut pieces = Vec::new();
                    if let Stop::End(at, terminal) = self.walk(junction, d, &mut pieces) {
                        branches.push((at, terminal, pieces));
                    }
                }
            }
            Stop::Nothing => {}
        }
        let count = branches.len() as u32;
        let ring = (!ring.is_empty()).then_some(ring.as_slice());
        let beam = transport(particle, &injector, ring);
        branches
            .into_iter()
            .map(|(at, terminal, pieces)| {
                let status = beam.map_err(Why::Ring).and_then(|beam| {
                    let there = beam.carry(&pieces);
                    let rate = terminal.rate(&there);
                    rate.and_then(|r| shared(r, count)).map_err(Why::Beam)
                });
                (at, status)
            })
            .collect()
    }
}
