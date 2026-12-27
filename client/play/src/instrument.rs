//! 只读仪器的右键分发：卷尺和井位勘测表。都只在本机读数，不改世界。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_player::{FrameInput, Hit};

impl VoxelGame {
    /// 返回右键是否已被某件仪器用掉。
    pub(crate) fn use_instrument(
        &mut self,
        input: &FrameInput,
        target: Option<Hit>,
        survival: Option<&Survival<'_>>,
        notes: &mut Vec<String>,
    ) -> bool {
        let used = self.use_measure_tape(input, target, survival, notes);
        #[cfg(feature = "factory")]
        let used = used || self.pick_well_survey(input, target, survival, notes);
        used
    }
}
