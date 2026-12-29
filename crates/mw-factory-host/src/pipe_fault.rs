//! 接不成线的流体管：按机器窗口的样子告诉玩家为什么不送液。

use crate::machine_window::{PIPE_BRANCH_IDLE, PIPE_CROWDED_IDLE, PIPE_LOOP_IDLE, PIPE_OPEN_IDLE};
use crate::{FactoryState, MachineWindow, WindowState};
use mw_logistics::net::Skipped;
use mw_world::{BlockPos, World};

impl FactoryState {
    /// `pos` 处是接不成线的流体管时给一个只有状态行的窗口；接得好好的为 `None`。
    pub fn pipe_fault_window(
        &self,
        world: &World,
        pos: BlockPos,
        rev: u64,
    ) -> Option<MachineWindow> {
        let factory = &self.industry.shop.factory;
        let pipes = self.industry.fluid_pipes();
        let why = pipes.refusal(world, &self.conduits, factory, &self.tanks, pos)?;
        let reason = match why {
            Skipped::NotConduit => return None,
            Skipped::NoEndpoint(_) | Skipped::SameEndpoint(_) => PIPE_OPEN_IDLE,
            Skipped::Ambiguous(_) => PIPE_CROWDED_IDLE,
            Skipped::Branch(_) => PIPE_BRANCH_IDLE,
            Skipped::Loop | Skipped::ArrowConflict(_) => PIPE_LOOP_IDLE,
        };
        Some(MachineWindow {
            feed: Default::default(),
            rev,
            state: WindowState::Idle,
            reason,
            reason_item: String::new(),
            missing: Vec::new(),
            progress: (0, 0),
            energy: 0,
            inputs: Vec::new(),
            outputs: Vec::new(),
            generator: None,
            recipes: Vec::new(),
            choice: None,
            must_pick: false,
            valve: None,
            meter: None,
            outages: None,
            pumped: None,
            faces: 0,
            tanks: Vec::new(),
            page: Vec::new(),
            process: None,
        })
    }
}
