//! Cables that do something beyond carrying power: switches, one-way valves and
//! meters. All of them are cable blocks or sit in a cable run. Drive shafts and
//! gearboxes, which carry rotation rather than power, are registered here too.

use crate::content::ContentError;
use crate::data::CableDef;
use mw_machine::{ConverterBlock, Factory};
use mw_power::convert::{Converter, LoadClass};
use mw_world::BlockId;

#[derive(Default)]
pub(crate) struct LineParts {
    switches: Vec<BlockId>,
    pub(crate) diodes: Vec<BlockId>,
    meters: Vec<BlockId>,
    shafts: Vec<BlockId>,
    gearboxes: Vec<BlockId>,
    converters: Vec<(BlockId, ConverterBlock)>,
}

impl LineParts {
    /// Note what a cable entry is besides a cable.
    pub(crate) fn cable(&mut self, def: &CableDef, block: BlockId) {
        if def.switch {
            self.switches.push(block);
        }
        if def.meter {
            self.meters.push(block);
        }
    }

    /// Note the blocks that carry rotation.
    pub(crate) fn mechanical(
        &mut self,
        shafts: &[String],
        gearboxes: &[String],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for name in shafts {
            self.shafts.push(block(name)?);
        }
        for name in gearboxes {
            self.gearboxes.push(block(name)?);
        }
        Ok(())
    }

    /// Note a converter cabinet or harmonic filter from the data file.
    pub(crate) fn converter(&mut self, kind: &str, block: BlockId) -> Result<(), ContentError> {
        let kind = match kind {
            "rectifier_silicon" => ConverterBlock::Cabinet(Converter::RectifierSilicon),
            "rectifier_carbide" => ConverterBlock::Cabinet(Converter::RectifierCarbide),
            "drive" => ConverterBlock::Cabinet(Converter::Drive),
            "filter" => ConverterBlock::Filter,
            other => return Err(ContentError(format!("unknown converter kind {other}"))),
        };
        self.converters.push((block, kind));
        Ok(())
    }

    /// Note a machine that converter cabinets help, judged by the station it works as.
    pub(crate) fn load(&mut self, station: &str, block: BlockId) {
        const MOTORS: [&str; 6] = [
            "water_pump",
            "pump_rig",
            "mixer",
            "centrifuge",
            "air_separator",
            "crusher",
        ];
        let class = if station.starts_with("electrolyzer") {
            LoadClass::Electrolysis
        } else if MOTORS.iter().any(|m| station.starts_with(m)) {
            LoadClass::Motor
        } else {
            return;
        };
        self.converters.push((block, ConverterBlock::Load(class)));
    }

    pub(crate) fn install(&self, factory: &mut Factory) {
        for &b in &self.switches {
            factory.cables.register_switch(b);
        }
        for &b in &self.diodes {
            factory.cables.register_diode(b);
        }
        for &b in &self.meters {
            factory.cables.register_meter(b);
        }
        for &b in &self.shafts {
            factory.cables.register_drive_shaft(b);
        }
        for &b in &self.gearboxes {
            factory.cables.register_gearbox(b);
        }
        for &(b, kind) in &self.converters {
            factory.cables.register_converter(b, kind);
        }
    }
}
