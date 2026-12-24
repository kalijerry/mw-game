//! 附着空间重力方块 120 Hz 步进、参考系唤醒、落定回写与外层 `Fleet::spawn_loose` 交接。

use crate::spaces::SpaceHost;
use mw_motion::Time;
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;
use mw_space_walk::ring_shape_of;

impl SpaceHost {
    /// 获取指定附着空间此刻的真实 `Placed`（供移除/停车撤出时换算外层速度）。
    pub(in crate::spaces) fn real_placed(&self, key: SpaceKey, now_ms: u64) -> Option<Placed> {
        let space = self.spaces.get(key)?;
        if let Some(ring) = self.rings.get(&key) {
            let now = Time::from_ms(i64::try_from(now_ms).unwrap_or(i64::MAX));
            return ring.placed_for(ring_shape_of(space), now);
        }
        let pose = self.yard.as_ref()?.fleet.pose(key)?;
        Some(Placed {
            grid: Grid::Straight,
            pose,
        })
    }
}
