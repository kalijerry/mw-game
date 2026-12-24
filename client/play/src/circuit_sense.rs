//! 停放维度给信号传感器报现状：只有天时。规则在 `mw-circuit`。

use crate::game::VoxelGame;
use mw_circuit::Senses;

impl VoxelGame {
    /// 只有天时的现状，停放的维度用。
    pub(crate) fn sky_senses(&self) -> Senses {
        let env = self.environment_view();
        Senses {
            night: env.is_night,
            moon: (env.day_index % 8) as u8,
            ..Senses::default()
        }
    }
}
