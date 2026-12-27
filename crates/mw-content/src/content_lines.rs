//! Cables that do something beyond carrying power: switches, one-way valves and
//! meters. All of them are cable blocks or sit in a cable run. Drive shafts and
//! gearboxes, which carry rotation rather than power, are registered here too.

use crate::content::ContentError;
use crate::data::{CableDef, HotMachineDef, MotorDef};
use mw_machine::Factory;
use mw_world::BlockId;

#[derive(Default)]
pub(crate) struct LineParts {
    switches: Vec<BlockId>,
    pub(crate) diodes: Vec<BlockId>,
    breakers: Vec<BlockId>,
    meters: Vec<BlockId>,
    shafts: Vec<BlockId>,
    gearboxes: Vec<BlockId>,
    motors: Vec<(BlockId, u32, u8)>,
    hot: Vec<(BlockId, u8)>,
}

impl LineParts {
    /// Note what a cable entry is besides a cable.
    pub(crate) fn cable(&mut self, def: &CableDef, block: BlockId) {
        if def.switch {
            self.switches.push(block);
        }
        if def.breaker {
            self.breakers.push(block);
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

    /// Note the single-machine motors and the machines too hot for some of them.
    pub(crate) fn motors(
        &mut self,
        motors: &[MotorDef],
        hot: &[HotMachineDef],
        block: &dyn Fn(&str) -> Result<BlockId, ContentError>,
    ) -> Result<(), ContentError> {
        for m in motors {
            self.motors.push((block(&m.block)?, m.pct, m.class));
        }
        for h in hot {
            self.hot.push((block(&h.block)?, h.class));
        }
        Ok(())
    }

    pub(crate) fn install(&self, factory: &mut Factory) {
        for &b in &self.switches {
            factory.cables.register_switch(b);
        }
        for &b in &self.breakers {
            factory.cables.register_breaker(b);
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
        for &(b, pct, class) in &self.motors {
            factory.cables.register_motor_unit(b, pct, class);
        }
        for &(b, class) in &self.hot {
            factory.cables.register_hot_machine(b, class);
        }
    }
}
