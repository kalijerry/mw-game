//! 工艺结构存档中分格罐的部分，流体按登记键保存。

use super::{fluid_key, new, Compartments, COMPARTMENT_CELLS};
use crate::process_site::{ProcessSpec, Unit};
use mw_machine::FluidId;
use mw_runtime::{Reader, Writer};

// Extra fields apply only to the new, uniquely identified blueprint. Existing
// process sites keep their byte layout, and the physical port buffers stay in machines.
pub(in crate::process_site) fn save(w: &mut Writer, unit: &Unit, fluids: &[String]) {
    let Some(tank) = &unit.compartments else {
        return;
    };
    for index in 0..usize::from(COMPARTMENT_CELLS) {
        if let Some(&fluid) = tank.kind(index) {
            let (held, reserved) = tank.volumes(index).expect("known cell");
            let key = fluid_key(fluids, fluid).expect("admitted fluid");
            let tag = if tank.designation(index).is_some() {
                2
            } else {
                1
            };
            w.u8(tag).str(key).u32(held as u32).u32(reserved as u32);
        } else {
            w.u8(0);
        }
    }
}

pub(in crate::process_site) fn load(
    r: &mut Reader<'_>,
    spec: &ProcessSpec,
    fluids: &[String],
) -> Result<Option<Compartments>, String> {
    let Some(mut tank) = new(spec) else {
        return Ok(None);
    };
    for index in 0..usize::from(COMPARTMENT_CELLS) {
        let designated = match r.u8()? {
            0 => continue,
            1 => false,
            2 => true,
            _ => return Err("分格储罐格状态无效".into()),
        };
        let key = r.str()?;
        let fluid = fluids
            .iter()
            .position(|registered| registered == key)
            .map(|index| index as FluidId + 1)
            .ok_or_else(|| format!("未知的分格储罐流体 {key}"))?;
        let held = u64::from(r.u32()?);
        let reserved = u64::from(r.u32()?);
        if !designated && held + reserved == 0 {
            return Err("空储液格带有流体编号".into());
        }
        if designated {
            tank.designate(index, Some(fluid))
                .map_err(|_| "储液格指定无效".to_string())?;
        }
        tank.reserve_at(index, fluid, held + reserved)
            .map_err(|_| "储液格超过容量".to_string())?;
        tank.fill(index, held)
            .map_err(|_| "储液格实存无效".to_string())?;
    }
    Ok(Some(tank))
}
