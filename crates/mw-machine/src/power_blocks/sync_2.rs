//! 从 `power_blocks` 拆出：`sync`、`refresh_sky`、`rewire` 等。

use super::*;

impl PowerBlocks {
    /// Apply world events in order. Returns true if any terminal came or went, in
    /// which case the caller rebuilds the network.
    pub fn sync(
        &mut self,
        grid: &mut Grid,
        node_of: impl Fn(BlockPos) -> usize,
        events: &[WorldEvent],
    ) -> bool {
        self.layout = Arc::default();
        let mut changed = false;
        for event in events {
            let WorldEvent::BlockChanged { pos, new, .. } = *event else {
                continue;
            };
            let saved = self.parked.remove(&pos);
            if let Some(t) = self.at.remove(&pos) {
                self.resident_rev = self.resident_rev.wrapping_add(1);
                self.sky.remove(pos);
                self.tides.remove(&pos);
                self.recovery.remove(&pos);
                self.boilers.remove(&pos);
                self.sited.remove(&pos);
                self.observed.remove(pos);
                match t {
                    Terminal::Source(i, _) => grid.retire_source(i),
                    Terminal::Store(i, _) => grid.retire_store(i),
                };
                changed = true;
            }
            let seq = self.next_seq;
            let port = |tier, width| Port {
                node: node_of(pos),
                tier,
                width,
                seq,
            };
            if let Some(g) = self.generators.get(&new) {
                let kind = if g.fuel.is_some() {
                    SourceKind::Fuel
                } else {
                    SourceKind::Free
                };
                let (tier, max_output) = creative_spec(&self.creative, pos, g);
                let src = Source {
                    port: port(tier, g.width),
                    kind,
                    priority: self.controls.at(pos).unwrap_or(g.priority),
                    max_output,
                };
                let i = grid.add_source(src);
                if let (Some(e), Some(fuel)) = (saved, g.fuel.as_ref()) {
                    grid.add_fuel(i, e.min(fuel.tank));
                }
                // A boiler keeps its warmth where a generator keeps fuel.
                if let (Some(e), Some(FreeModel::Hrsg { .. })) = (saved, g.free) {
                    grid.add_fuel(i, e);
                }
                if g.free.is_some_and(FreeModel::reads_terrain) {
                    self.sited.insert(pos);
                }
                if g.free.is_some_and(FreeModel::uses_sky) {
                    self.sky.add(pos, new);
                }
                if matches!(g.free, Some(FreeModel::Hrsg { .. })) {
                    self.boilers.insert(pos);
                }
                if g.free == Some(FreeModel::Recover) {
                    self.recovery.insert(pos);
                }
                g.free.inspect(|f| f.seed(grid, i, max_output));
                self.at.insert(pos, Terminal::Source(i, new));
                self.resident_rev = self.resident_rev.wrapping_add(1);
            } else if let Some(s) = self.storages.get(&new) {
                let store = Store {
                    port: port(s.tier, s.width),
                    capacity: s.capacity,
                    leak: s.leak,
                    charge: s.charge,
                    priority: self.controls.at(pos).unwrap_or(s.priority),
                    shared: None,
                };
                let i = grid.add_store(store);
                if let Some(e) = saved {
                    grid.set_stored(i, e.min(s.capacity));
                }
                self.at.insert(pos, Terminal::Store(i, new));
                self.resident_rev = self.resident_rev.wrapping_add(1);
            } else {
                continue;
            }
            self.observed.insert(pos, new);
            self.next_seq += 1;
            changed = true;
        }
        changed
    }

    /// Re-read the sky above every sun-driven source whose column saw a change, and
    /// check newly placed ones. Call after [`PowerBlocks::sync`].
    pub fn refresh_sky(&mut self, world: &dyn BlockAccess, events: &[WorldEvent]) {
        if !self.sky.is_empty() {
            self.sky.refresh(world, events);
        }
    }

    /// Move terminals to their nodes in a rebuilt network, with one grid rebuild.
    /// `tiers` is [`crate::Factory::driven_tiers`] of the same network.
    pub fn rewire(&mut self, grid: &mut Grid, net: &Network, tiers: &BTreeMap<usize, u8>) {
        self.bind(grid, net, tiers);
    }

    pub(crate) fn bind(&mut self, grid: &mut Grid, net: &Network, tiers: &BTreeMap<usize, u8>) {
        let attach = &net.attach;
        let (mut sources, mut stores) = (Vec::new(), Vec::new());
        for (pos, t) in &self.at {
            let Some(&node) = attach.get(pos) else {
                continue;
            };
            match *t {
                Terminal::Source(i, _) => sources.push((i, node)),
                Terminal::Store(i, _) => stores.push((i, node)),
            }
        }
        self.site.rewire(attach, &mut sources, &mut stores);
        grid.set_terminal_nodes(&sources, &stores);
        self.rebind_driven(grid, net, tiers);
    }
}
