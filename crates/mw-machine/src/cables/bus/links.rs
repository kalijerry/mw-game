//! 从 `bus` 拆出：`links`。

use super::*;
use mw_power::convert::AcRule;
use std::collections::BTreeSet;

impl Bus {
    /// Links between bus lines, terminals into the grid, and remote pairs.
    /// `cables` gives the grid node of a cable block, `bus` the node of a bus
    /// line. Returns the links and the grid node each paired station uses.
    pub(in super::super) fn links(
        &self,
        cables: &CableIndex,
        bus: &BTreeMap<BlockPos, usize>,
        attach: &BTreeMap<BlockPos, usize>,
        filtered: &impl Fn(BlockPos) -> bool,
        ac: Option<AcRule>,
    ) -> (Vec<Link>, BTreeMap<BlockPos, usize>) {
        let lines = self.lines();
        let mut links = Vec::new();
        let broken = broken_runs(&lines);
        let lengths = run_lengths(&lines, &broken, |p| self.is_direct(p));
        for (&pos, &(cap, _)) in &lines {
            for face in [Face::PosX, Face::PosY, Face::PosZ] {
                let q = pos.neighbor(face);
                let Some(&(other, _)) = lines.get(&q) else {
                    continue;
                };
                if broken.contains(&pos)
                    || broken.contains(&q)
                    || self.is_direct(pos) != self.is_direct(q)
                {
                    continue;
                }
                let capacity = cap.min(other);
                links.push(Link {
                    a: bus[&pos],
                    b: bus[&q],
                    kind: LinkKind::Cable {
                        rated_tier: MAX_TIER,
                    },
                    capacity: match (ac, lengths.get(&pos)) {
                        (Some(rule), Some(&n)) => rule.capacity(capacity, n),
                        _ => capacity,
                    },
                });
            }
        }
        // A cable first; otherwise the node of a machine or generator beside it.
        let grid_side = |pos: BlockPos| {
            Face::ALL
                .iter()
                .find_map(|&f| cables.get(pos.neighbor(f)))
                .or_else(|| {
                    Face::ALL
                        .iter()
                        .find_map(|&f| attach.get(&pos.neighbor(f)).copied())
                })
        };
        // The bus line node beside `pos`, on the direct or the alternating side.
        let line_side = |pos: BlockPos, direct: bool| {
            Face::ALL.iter().find_map(|&f| {
                let q = pos.neighbor(f);
                (self.is_direct(q) == direct).then(|| bus.get(&q).copied())?
            })
        };
        let mut stations = BTreeMap::new();
        for (&pos, &kind) in &self.at {
            match kind {
                BusBlock::Terminal { tier } => {
                    let Some(a) = grid_side(pos) else { continue };
                    let Some(b) = line_side(pos, false) else {
                        continue;
                    };
                    links.push(Link {
                        a,
                        b,
                        kind: LinkKind::Terminal { tier },
                        capacity: rated_power(tier) * 4,
                    });
                }
                BusBlock::Remote | BusBlock::Dock => {
                    if let (Some(node), Some(_)) = (grid_side(pos), self.pairs.get(&pos)) {
                        stations.insert(pos, node);
                    }
                }
                BusBlock::Station { tier } => {
                    let (Some(a), Some(b)) = (grid_side(pos), line_side(pos, true)) else {
                        continue;
                    };
                    if filtered(pos) {
                        links.push(Link {
                            a,
                            b,
                            kind: LinkKind::Terminal { tier },
                            capacity: rated_power(tier) * 8,
                        });
                    }
                }
                BusBlock::Line { .. } | BusBlock::Direct { .. } => {}
            }
        }
        let mut live = BTreeMap::new();
        for (a, b) in self.pairs() {
            if let (Some(&na), Some(&nb)) = (stations.get(&a), stations.get(&b)) {
                let docks = self.is_dock(a) && self.is_dock(b);
                if !docks {
                    live.insert(a, na);
                    live.insert(b, nb);
                }
                links.push(Link {
                    a: na,
                    b: nb,
                    kind: LinkKind::Remote,
                    capacity: if docks {
                        DOCK_CAPACITY
                    } else {
                        REMOTE_CAPACITY
                    },
                });
            }
        }
        (links, live)
    }
}

/// How many blocks each alternating-current run holds, by position. Direct-current lines are
/// left out, so they keep their full capacity.
fn run_lengths(
    lines: &BTreeMap<BlockPos, (Power, bool)>,
    broken: &BTreeSet<BlockPos>,
    direct: impl Fn(BlockPos) -> bool,
) -> BTreeMap<BlockPos, usize> {
    let mut out = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let live = |p: &BlockPos| lines.contains_key(p) && !broken.contains(p) && !direct(*p);
    for &start in lines.keys() {
        if !live(&start) || !seen.insert(start) {
            continue;
        }
        let mut run = vec![start];
        let mut next = 0;
        while let Some(&at) = run.get(next) {
            next += 1;
            for face in Face::ALL {
                let q = at.neighbor(face);
                if live(&q) && seen.insert(q) {
                    run.push(q);
                }
            }
        }
        let length = run.len();
        out.extend(run.into_iter().map(|p| (p, length)));
    }
    out
}

/// A busbar run that is too long to carry its rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BusRun {
    /// Connected blocks in the run.
    pub length: usize,
    /// What the block at the asked position can still carry.
    pub capacity: Power,
    pub rated: Power,
}

impl Bus {
    /// The derated run at `pos`, or beside it for a terminal. `None` when nothing is lost.
    pub(in super::super) fn long_run(&self, pos: BlockPos, rule: AcRule) -> Option<BusRun> {
        let lines = self.lines();
        let at = match self.at.get(&pos)? {
            BusBlock::Line { .. } => pos,
            BusBlock::Terminal { .. } => Face::ALL
                .iter()
                .map(|&f| pos.neighbor(f))
                .find(|q| lines.contains_key(q) && !self.is_direct(*q))?,
            _ => return None,
        };
        let broken = broken_runs(&lines);
        let lengths = run_lengths(&lines, &broken, |p| self.is_direct(p));
        let (length, rated) = (*lengths.get(&at)?, lines.get(&at)?.0);
        let capacity = rule.capacity(rated, length);
        (capacity < rated).then_some(BusRun {
            length,
            capacity,
            rated,
        })
    }
}
