//! 将旧一级单罐按格序接管，保留已在分格账上的实存和预留。

use super::{fluid_key, ProcessSite, CELL_T1_ML, COMPARTMENT_CELLS, COMPARTMENT_TANK_ID};
use mw_machine::FluidId;
use mw_world::BlockPos;

impl ProcessSite {
    /// 确认当前位置的蓝图后，将旧单罐全部实存记入分格账，散架时也可以接管。
    /// 返回成功后，调用方必须从原罐移除同一批液体。
    pub fn adopt_legacy_t1(
        &mut self,
        blueprint: Option<&str>,
        pos: BlockPos,
        fluid: FluidId,
        amount: u32,
    ) -> bool {
        if blueprint != Some(COMPARTMENT_TANK_ID) {
            return false;
        }
        let mut state = self.shared.write().unwrap_or_else(|e| e.into_inner());
        if fluid_key(&state.fluid_keys, fluid).is_none() {
            return false;
        }
        let Some(tank) = state
            .units
            .get_mut(&pos)
            .and_then(|u| u.compartments.as_mut())
        else {
            return false;
        };
        let mut candidate = tank.clone();
        let mut remaining = u64::from(amount);
        for index in 0..usize::from(COMPARTMENT_CELLS) {
            if candidate.kind(index).is_some_and(|&kind| kind != fluid) {
                continue;
            }
            let (held, reserved) = candidate.volumes(index).expect("known cell");
            let accepted = remaining.min(CELL_T1_ML - held - reserved);
            candidate
                .reserve_at(index, fluid, accepted)
                .expect("checked capacity");
            candidate
                .fill(index, accepted)
                .expect("just reserved this volume");
            remaining -= accepted;
            if remaining == 0 {
                *tank = candidate;
                return true;
            }
        }
        false
    }
}
