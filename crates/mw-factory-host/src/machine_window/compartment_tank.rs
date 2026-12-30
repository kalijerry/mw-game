//! 分格罐机器窗口的实存液槽和当前入液阻塞提示。

use crate::{FactoryState, MachineWindow, ProcessWindow, SideTank, WindowState};
use mw_machine::industry_misc::tank::CELL_T1_ML;
use mw_machine::FluidId;
use mw_world::BlockPos;

/// 分格罐已完整成形，可存取流体。
pub const COMPARTMENT_TANK_READY: u8 = 70;
/// 指定格容积不足；原因参数为从一开始的格号。
pub const COMPARTMENT_CELL_FULL: u8 = 71;
/// 指定格已绑定另一种流体；原因参数为从一开始的格号。
pub const COMPARTMENT_CELL_MIXED: u8 = 72;
/// 自动入口没有能接收这一批液体的格。
pub const COMPARTMENT_AUTO_FULL: u8 = 73;
/// 分格罐缺少部件，已暂停搬运。
pub const COMPARTMENT_TANK_BROKEN: u8 = 74;

const CELL_CAPACITY: u32 = CELL_T1_ML as u32;
const FLUID_IN: u8 = 2;

impl FactoryState {
    pub(super) fn describe_compartment_tank(&self, pos: BlockPos, window: &mut MachineWindow) {
        let Some(cells) = self.process.compartment_volumes(pos) else {
            return;
        };
        let reason = window
            .process
            .as_ref()
            .filter(|process| process.formed)
            .map_or((COMPARTMENT_TANK_BROKEN, String::new()), |process| {
                reason(process, &cells, |key| self.industry.shop.fluid_id(key))
            });
        if let Some((fluids, cells)) = self.process.compartment_settings(pos) {
            window.page = super::CompartmentTankSettings { fluids, cells }.encode();
        }
        window.state = WindowState::Idle;
        (window.reason, window.reason_item) = reason;
        window.tanks = cells
            .into_iter()
            .map(|(fluid, amount, _)| SideTank {
                output: false,
                fluid: fluid
                    .and_then(|id| self.industry.fluid_key(id))
                    .unwrap_or_default()
                    .to_owned(),
                amount,
                capacity: CELL_CAPACITY,
            })
            .collect();
    }
}

fn reason(
    process: &ProcessWindow,
    cells: &[(Option<FluidId>, u32, u32)],
    fluid_id: impl Fn(&str) -> Option<FluidId>,
) -> (u8, String) {
    let blocked = process
        .ports
        .iter()
        .filter(|port| port.kind == FLUID_IN)
        .filter_map(|port| {
            let (key, needed, _) = port
                .contents
                .iter()
                .find(|(_, ml, fluid)| *fluid && *ml > 0)?;
            let fluid = fluid_id(key)?;
            let index = usize::from(port.index);
            let code = match cells.get(index) {
                Some(&(bound, _, _)) if bound.is_some_and(|kind| kind != fluid) => {
                    COMPARTMENT_CELL_MIXED
                }
                Some(&(_, held, reserved)) if *needed > room(held, reserved) => {
                    COMPARTMENT_CELL_FULL
                }
                None if index == cells.len()
                    && !cells.iter().any(|&(bound, held, reserved)| {
                        bound.is_none_or(|kind| kind == fluid) && *needed <= room(held, reserved)
                    }) =>
                {
                    COMPARTMENT_AUTO_FULL
                }
                _ => return None,
            };
            Some((index, code))
        })
        .min_by_key(|&(index, _)| index);
    match blocked {
        Some((index, code @ (COMPARTMENT_CELL_FULL | COMPARTMENT_CELL_MIXED))) => {
            (code, (index + 1).to_string())
        }
        Some((_, code)) => (code, String::new()),
        None => (COMPARTMENT_TANK_READY, String::new()),
    }
}

fn room(held: u32, reserved: u32) -> u32 {
    CELL_CAPACITY.saturating_sub(held).saturating_sub(reserved)
}
