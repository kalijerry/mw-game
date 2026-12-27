//! 厂房名册：每座成形的厂里装着哪些工序、出入口在哪、停没停。全厂统筹据此派活。

use std::collections::BTreeMap;

use mw_plant_line::Res;
use mw_world::BlockPos;

use crate::hall::Hall;
use crate::site::PlantSite;
use crate::view::{PortKind, Stall};

/// 厂里一种工序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Process {
    /// 一批投料。
    pub inputs: Vec<(u32, u32)>,
    /// 一批产出。
    pub outputs: Vec<(u32, u32)>,
    /// 一批用的流体，毫升。
    pub fluids_in: Vec<(u32, u32)>,
    /// 一批出的流体，毫升。
    pub fluids_out: Vec<(u32, u32)>,
    /// 一批多久，毫秒。
    pub ms: u64,
    /// 配套齐全、能干活的工位数。
    pub units: u64,
}

/// 一座成形的厂房。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Roll {
    /// 厂房终端。
    pub terminal: BlockPos,
    /// 装着的工序。
    pub processes: Vec<Process>,
    /// 嵌在外壳里的出入口。
    pub ports: BTreeMap<BlockPos, PortKind>,
    /// 有工位在干活，或厂里有货在路上。
    pub busy: bool,
    /// 停着，而且补固体料也开不了工。
    pub stuck: bool,
}

impl PlantSite {
    /// `pos` 是哪种出入口；不在成形的厂房外壳上为 `None`。
    pub fn port_kind(&self, pos: BlockPos) -> Option<PortKind> {
        let live = |h: &&Hall| h.formed.is_some() && h.yields_to.is_none();
        let mut halls = self.halls.values().filter(live);
        halls.find_map(|h| h.ports.get(&pos).copied())
    }

    /// 全部成形的厂房，按终端位置排；同一间里闲着的第二个终端不列。
    pub fn roster(&self) -> Vec<Roll> {
        let halls = self.halls.iter();
        halls
            .filter(|(_, h)| h.formed.is_some() && h.yields_to.is_none())
            .filter_map(|(&terminal, hall)| {
                let view = self.view(terminal)?;
                let mut units: BTreeMap<usize, u64> = BTreeMap::new();
                for &index in hall.devices.values() {
                    *units.entry(index).or_default() += 1;
                }
                let process = |(index, units): (usize, u64)| {
                    let spec = self.catalog.devices.get(index)?;
                    let recipe = &spec.recipe;
                    Some(Process {
                        inputs: recipe.inputs.clone(),
                        outputs: recipe.outputs.clone(),
                        fluids_in: recipe.fluids.inputs.clone(),
                        fluids_out: recipe.fluids.outputs.clone(),
                        ms: recipe.modes.first()?.duration_ms,
                        units,
                    })
                };
                Some(Roll {
                    terminal,
                    processes: units.into_iter().filter_map(process).collect(),
                    ports: hall.ports.clone(),
                    busy: view.busy > 0 || !hall.haul.trips.is_empty(),
                    stuck: !matches!(view.stall, None | Some(Stall::Input(Res::Item(_)))),
                })
            })
            .collect()
    }
}
