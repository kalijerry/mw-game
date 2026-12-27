//! 右键水位计：报现在的库水位，丰水期留库还是放水按它决定。只读，不改状态。

use crate::{Industry, UseHandler};
use mw_mod_factory::LEVEL_NOTICES;
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.river_gauges.readout(pos).is_some()
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let Some(r) = ind.river_gauges.readout(pos) else {
        return false;
    };
    let quarter = r.water.saturating_mul(4) / r.capacity.max(1);
    ind.set_notice(LEVEL_NOTICES[quarter.min(3) as usize]);
    true
}

impl Industry {
    /// 登记水位计的“使用”：看水位。
    pub fn register_river_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}
