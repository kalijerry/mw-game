//! 从 `bus` 拆出：`links`。

use super::*;

impl Bus {
    /// Links between bus lines, terminals into the grid, and remote pairs.
    /// `cables` gives the grid node of a cable block, `bus` the node of a bus
    /// line. Returns the links and the grid node each paired station uses.
    pub(in super::super) fn links(
        &self,
        cables: &CableIndex,
        bus: &BTreeMap<BlockPos, usize>,
        attach: &BTreeMap<BlockPos, usize>,
    ) -> (Vec<Link>, BTreeMap<BlockPos, usize>) {
        let lines = self.lines();
        let mut links = Vec::new();
        let broken = broken_runs(&lines);
        for (&pos, &(cap, _)) in &lines {
            for face in [Face::PosX, Face::PosY, Face::PosZ] {
                let q = pos.neighbor(face);
                let Some(&(other, _)) = lines.get(&q) else {
                    continue;
                };
                if broken.contains(&pos) || broken.contains(&q) {
                    continue;
                }
                links.push(Link {
                    a: bus[&pos],
                    b: bus[&q],
                    kind: LinkKind::Cable {
                        rated_tier: MAX_TIER,
                    },
                    capacity: cap.min(other),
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
        let mut stations = BTreeMap::new();
        for (&pos, &kind) in &self.at {
            match kind {
                BusBlock::Terminal { tier } => {
                    let Some(a) = grid_side(pos) else { continue };
                    let Some(&b) = Face::ALL.iter().find_map(|&f| bus.get(&pos.neighbor(f))) else {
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
                BusBlock::Line { .. } => {}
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
