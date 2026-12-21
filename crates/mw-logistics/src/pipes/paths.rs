//! Which packets must look for a new way after one segment changed, and one
//! search for all that are bound for the same place.
use super::{Packet, Pipes};
use crate::route::{FastestPath, Routes};
use crate::{Blocked, Cell};
use std::collections::{BTreeMap, BTreeSet};

/// Searches from a destination, for two or more packets of one size without a
/// way to it. Good only while the segments stay the same.
pub(super) struct SharedWays(BTreeMap<(Cell, u32), Option<Routes>>);

impl SharedWays {
    /// The way a search from `at` would find, next hop last. `None` if this packet
    /// shares its destination with no other.
    pub(super) fn route(
        &mut self,
        pipes: &Pipes,
        at: Cell,
        packet: &Packet,
    ) -> Option<Result<Vec<Cell>, Blocked>> {
        let (to, count) = (packet.destination?, packet.stack.count);
        let near = self.0.get_mut(&(to, count))?;
        let near = near.get_or_insert_with(|| {
            FastestPath {
                segments: &pipes.segments,
                packet: count,
            }
            .search_until(pipes, to, None, u64::MAX)
        });
        Some(near.way_back(pipes, at).ok_or(Blocked::NoRoute))
    }
}

impl Pipes {
    pub(super) fn shared_ways(&self) -> SharedWays {
        let mut seen = BTreeSet::new();
        let lost = self.cargo.iter().filter(|(_, t)| t.route.is_empty());
        let shared = lost.filter_map(|(&at, t)| {
            let key = (t.packet.destination?, t.packet.stack.count);
            (key.0 != at && !seen.insert(key)).then_some((key, None))
        });
        SharedWays(shared.collect())
    }

    /// A segment went away. Ways that avoid it stay the fastest.
    pub(super) fn drop_paths_through(&mut self, at: Cell) {
        for t in self.cargo.values_mut().filter(|t| t.route.contains(&at)) {
            t.route.clear();
        }
    }

    /// A segment appeared. Only a way through it that is at least as fast as
    /// the present one can change the choice. One search from the new segment
    /// answers that for all packets of the same size.
    pub(super) fn drop_slower_paths(&mut self, at: Cell) {
        let new = self.segments[&at];
        let mut groups = BTreeMap::<u32, Vec<(Cell, Cell, u64)>>::new();
        for (&from, t) in &self.cargo {
            let (count, Some(&to)) = (t.packet.stack.count, t.route.first()) else {
                continue;
            };
            if count > new.packet {
                continue;
            }
            let cells = t.route.iter().chain([&from]);
            let left = cells.map(|c| u64::from(self.segments[c].service_ms)).sum();
            groups.entry(count).or_default().push((from, to, left));
        }
        for (count, packets) in groups {
            let limit = packets.iter().map(|p| p.2).max().unwrap_or(0);
            let near = FastestPath {
                segments: &self.segments,
                packet: count,
            }
            .search_until(self, at, None, limit);
            for (from, to, left) in packets {
                let (Some(a), Some(b)) = (near.time(from), near.time(to)) else {
                    continue;
                };
                // The new segment is counted at the end of both halves.
                if a + b - u64::from(new.service_ms) <= left {
                    self.cargo.get_mut(&from).unwrap().route.clear();
                }
            }
        }
    }
}
