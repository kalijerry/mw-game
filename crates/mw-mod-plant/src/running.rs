//! 厂里某一台设备此刻在不在干活，给画面用。
//!
//! 同型号的设备合成一组推进，只记得组里有几批在做，不记哪一台在做；
//! 这里按位置从前往后数，前几台算在干活，所以停一批只会让最后一台停下。

use mw_plant_line::Res;
use mw_plant_parts::Module;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

use crate::hall::Hall;
use crate::site::PlantSite;
use crate::view::PieceView;

impl PlantSite {
    /// `pos` 这台设备在不在干活；配套组件看它那一组。不是成形厂房里的设备为 `None`。
    pub fn device_running(&self, pos: BlockPos) -> Option<bool> {
        let hall = self.halls.values().find(|h| h.pieces.contains_key(&pos))?;
        let rig = hall.rigs.of(pos)?;
        if rig.modules.contains_key(&pos) {
            return Some(rig.stations.keys().any(|&p| self.runs(hall, p)));
        }
        Some(self.runs(hall, pos))
    }

    /// `terminal` 那座厂房上一刻分到的电；没有这座厂房或还没推进过为 `None`。
    pub fn hall_power(&self, terminal: BlockPos) -> Option<u64> {
        self.halls.get(&terminal)?.power
    }

    fn runs(&self, hall: &Hall, pos: BlockPos) -> bool {
        let Some(index) = hall.devices.get(&pos) else {
            return false;
        };
        let Some(spec) = self.catalog.devices.get(*index) else {
            return false;
        };
        if !spec.also.is_empty() {
            let ahead = hall.devices.range(..pos).filter(|(_, i)| *i == index);
            return hall.line.busy_of(&spec.model) > ahead.count() as u64;
        }
        let mut groups = hall.line.groups();
        let group = hall.placed.get(&pos);
        let own = groups.find(|(id, _)| id.model == spec.model && Some(&id.recipe) == group);
        let same = |(p, i): &(&BlockPos, &usize)| *i == index && hall.placed.get(*p) == group;
        let ahead = || hall.devices.range(..pos).filter(same);
        own.is_some_and(|(_, group)| group.busy() > ahead().count() as u64)
    }

    /// `pos` 这个组件的状态；不是成形厂房里的设备或配套为 `None`。
    pub fn piece_view(&self, pos: BlockPos) -> Option<PieceView> {
        let mut halls = self.halls.iter();
        let (&terminal, hall) = halls.find(|(_, h)| h.pieces.contains_key(&pos))?;
        let rig = hall.rigs.of(pos)?;
        let module = rig.modules.get(&pos).copied();
        let ready = rig
            .stations
            .iter()
            .filter(|(p, _)| !rig.lacking.contains_key(p));
        let spec = |i: &usize| self.catalog.devices.get(*i);
        let demand = ready.filter_map(|(_, i)| spec(i)?.recipe.modes.first());
        let mut modules: BTreeMap<Module, usize> = BTreeMap::new();
        for &m in rig.modules.values() {
            *modules.entry(m).or_default() += 1;
        }
        let shown = rig
            .stations
            .iter()
            .filter(|(p, _)| module.is_some() || **p == pos);
        let (mut needs, mut outputs) = (BTreeMap::new(), BTreeSet::new());
        for recipe in shown.filter_map(|(_, i)| spec(i)).flat_map(|s| s.recipes()) {
            let item = |&(id, _): &(u32, u32)| Res::Item(id);
            let fluid = |&(id, _): &(u32, u32)| Res::Fluid(id);
            let fluids = recipe.fluids.inputs.iter().map(|e| (fluid(e), e.1));
            for (res, n) in recipe.inputs.iter().map(|e| (item(e), e.1)).chain(fluids) {
                let most = needs.entry(res).or_insert(0);
                *most = u64::from(n).max(*most);
            }
            outputs.extend(recipe.outputs.iter().map(item));
            outputs.extend(recipe.fluids.outputs.iter().map(fluid));
        }
        let ledger = &hall.line.ledger;
        let held = |res: Res| {
            let n: u64 = [&ledger.stock, &ledger.ready]
                .iter()
                .filter_map(|s| s.get(&res))
                .sum();
            (res, n)
        };
        let lacking = match module {
            Some(_) => rig.lacking.values().flatten().copied().collect(),
            None => rig.lacking.get(&pos).cloned().unwrap_or_default(),
        };
        let busy = rig.stations.keys().filter(|&&p| self.runs(hall, p)).count();
        let windowed = hall
            .devices
            .get(&pos)
            .and_then(spec)
            .is_some_and(|d| d.window);
        Some(PieceView {
            unlinked: windowed && !hall.linked.contains(&pos),
            terminal,
            module,
            running: self.device_running(pos)?,
            stations: rig.stations.len(),
            busy,
            modules: modules.into_iter().collect(),
            on: self.switch(pos),
            off: rig.off.len(),
            lacking,
            demand: demand.map(|m| m.power).sum(),
            inputs: needs.into_iter().map(|(r, n)| (r, held(r).1, n)).collect(),
            outputs: outputs.into_iter().map(held).collect(),
        })
    }
}
