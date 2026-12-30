//! 分格储罐通过工厂窗口更新单格指定流体。

use crate::FactoryState;
use mw_machine::industry_misc::tank::TankError;
use mw_machine::FluidId;
use mw_mod_factory::compartment_spec::{self, OCCUPIED, UNAVAILABLE, UNKNOWN_CELL, UNKNOWN_FLUID};
use mw_runtime::action::Reject;
use mw_world::BlockPos;

fn reason(error: TankError) -> &'static str {
    match error {
        TankError::WrongFluid(_) => OCCUPIED,
        TankError::UnknownCell(_) => UNKNOWN_CELL,
        TankError::UnknownFluid => UNKNOWN_FLUID,
        _ => UNAVAILABLE,
    }
}

impl FactoryState {
    fn compartment_config(&self, spec: &str) -> Result<(usize, Option<FluidId>), &'static str> {
        let (cell, key) = compartment_spec::parse(spec).ok_or("储液格设置格式无效")?;
        let fluid = key
            .map(|key| self.industry.shop.fluid_id(key).ok_or(UNKNOWN_FLUID))
            .transpose()?;
        Ok((cell, fluid))
    }

    pub(super) fn check_compartment_config(&self, pos: BlockPos, spec: &str) -> Result<(), Reject> {
        let (cell, fluid) = self.compartment_config(spec).map_err(Reject::Invalid)?;
        self.process
            .check_compartment_setting(pos, cell, fluid)
            .map_err(|error| Reject::Invalid(reason(error)))
    }

    pub(super) fn apply_compartment_config(
        &mut self,
        pos: BlockPos,
        spec: &str,
    ) -> Result<(), String> {
        let (cell, fluid) = self.compartment_config(spec)?;
        self.process
            .set_compartment_setting(pos, cell, fluid)
            .map_err(|error| format!("第 {} 格：{}", cell + 1, reason(error)))
    }
}
