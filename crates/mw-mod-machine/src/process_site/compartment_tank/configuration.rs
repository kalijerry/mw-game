//! 分格罐的单格流体指定、权威预检和窗口配置快照。

use super::{fluid_key, formed_tank, ProcessSite, TankError, COMPARTMENT_CELLS};
use mw_machine::FluidId;
use mw_world::BlockPos;

/// 已登记的流体键，以及各格指定的键和预留毫升。
type CompartmentChoices = (Vec<String>, Vec<(String, u32)>);

impl ProcessSite {
    /// 已登记的流体，以及各格指定的稳定键和预留毫升。未成形时也可读。
    pub fn compartment_settings(&self, pos: BlockPos) -> Option<CompartmentChoices> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        let tank = state.units.get(&pos)?.compartments.as_ref()?;
        let cells = (0..usize::from(COMPARTMENT_CELLS))
            .map(|cell| {
                let key = tank
                    .designation(cell)
                    .and_then(|&id| fluid_key(&state.fluid_keys, id))
                    .unwrap_or_default();
                let (_, reserved) = tank.volumes(cell).expect("known cell");
                (key.to_owned(), reserved as u32)
            })
            .collect();
        Some((state.fluid_keys.clone(), cells))
    }

    /// 在已成形结构上核对一项指定或解除请求，格下标从零开始。
    pub fn check_compartment_setting(
        &self,
        pos: BlockPos,
        cell: usize,
        fluid: Option<FluidId>,
    ) -> Result<(), TankError> {
        let state = self.shared.read().unwrap_or_else(|e| e.into_inner());
        check_fluid(&state.fluid_keys, fluid)?;
        let tank = state
            .units
            .get(&pos)
            .filter(|unit| unit.formed)
            .and_then(|unit| unit.compartments.as_ref())
            .ok_or(TankError::Unavailable)?;
        tank.check_designation(cell, fluid.as_ref())
    }

    /// 落地一项指定或解除请求，同时再次核对是否成形、流体和原格账目。
    pub fn set_compartment_setting(
        &mut self,
        pos: BlockPos,
        cell: usize,
        fluid: Option<FluidId>,
    ) -> Result<(), TankError> {
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        check_fluid(&state.fluid_keys, fluid)?;
        formed_tank(&mut state, pos)?.designate(cell, fluid)
    }
}

fn check_fluid(keys: &[String], fluid: Option<FluidId>) -> Result<(), TankError> {
    if fluid.is_some_and(|id| fluid_key(keys, id).is_none()) {
        return Err(TankError::UnknownFluid);
    }
    Ok(())
}
