//! 束流装置在工厂运行态里的接线：认方块、存档，把收不到束的终端停着，给页面读数。

use std::collections::{BTreeMap, BTreeSet};

use mw_beam::Terminal;
use mw_mod_beam::{BeamSite, Cell, Status};
use mw_world::{BlockPos, BlockRegistry, WorldEvent};

use crate::FactoryState;

/// 束线方块，不带 `base:`。
const BLOCKS: [(&str, Cell); 16] = [
    ("beam_source_proton", Cell::ProtonSource),
    ("beam_source_electron", Cell::ElectronSource),
    ("beam_pipe", Cell::Pipe),
    ("beam_cavity", Cell::Cavity),
    ("beam_quad", Cell::Quad),
    ("beam_bend_t1", Cell::Bend(1)),
    ("beam_bend_t2", Cell::Bend(2)),
    ("beam_junction", Cell::Junction),
    ("beam_implanter", Cell::End(Terminal::Implant)),
    ("beam_lithography", Cell::End(Terminal::Lithography)),
    ("beam_isotope", Cell::End(Terminal::Isotope)),
    ("beam_radiography", Cell::End(Terminal::Radiography)),
    ("heavy_target_station", Cell::End(Terminal::Heavy)),
    ("antimatter_target", Cell::End(Terminal::Antimatter)),
    ("plant_pump", Cell::Pump),
    ("plant_power", Cell::Power),
];

/// 一个世界里的束线。
pub(crate) struct BeamLines {
    site: BeamSite,
    /// 收不到束的终端；束线方块变了才重算。
    held: BTreeSet<BlockPos>,
    /// 收得到束的终端各分到几成。
    rates: BTreeMap<BlockPos, u32>,
}

impl BeamLines {
    pub(crate) fn new(blocks: &dyn BlockRegistry) -> Self {
        Self {
            site: BeamSite::new(blocks, &BLOCKS),
            held: BTreeSet::new(),
            rates: BTreeMap::new(),
        }
    }

    fn retrace(&mut self) {
        self.held.clear();
        self.rates.clear();
        for (pos, status) in self.site.status() {
            match status {
                Ok(rate) => {
                    self.rates.insert(pos, rate);
                }
                Err(_) => {
                    self.held.insert(pos);
                }
            }
        }
    }

    pub(crate) fn rate(&self, terminal: BlockPos) -> Option<u32> {
        self.rates.get(&terminal).copied()
    }

    pub(crate) fn apply(&mut self, events: &[WorldEvent]) {
        if self.site.apply(events) {
            self.retrace();
        }
    }

    /// 此刻收得到合用束流的终端。
    pub(crate) fn fed(&self) -> BTreeSet<BlockPos> {
        let ends = self.site.terminals();
        ends.difference(&self.held).copied().collect()
    }

    pub(crate) fn held(&self) -> &BTreeSet<BlockPos> {
        &self.held
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        self.site.save()
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.site.load(bytes)?;
        self.retrace();
        Ok(())
    }
}

impl FactoryState {
    /// `pos` 是离子源时，各终端此刻收到什么；否则为 `None`。
    pub fn beam_view(&self, pos: BlockPos) -> Option<Vec<Status>> {
        let site = &self.beams.site;
        site.is_source(pos)
            .then(|| site.status().into_values().collect())
    }
}
