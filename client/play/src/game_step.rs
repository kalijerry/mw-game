//! 单帧推进入口：远端局交给远端帧；远端尚未就绪或载具仍在等待时冻结画面。

use crate::game::{FrameOutput, VoxelGame};
use crate::survival::Survival;
use mw_player::FrameInput;

impl VoxelGame {
    pub(crate) fn step(
        &mut self,
        input: &FrameInput,
        dt: f32,
        survival: Option<&mut Survival<'_>>,
    ) -> (FrameOutput, bool) {
        self.times.begin();
        if !self.remote_ready() || self.awaiting_vehicles() {
            let frame = self.frozen_remote_frame();
            self.times.finish_part("frozen");
            return (frame, true);
        }
        self.remote_step(input, dt, survival)
    }
}
