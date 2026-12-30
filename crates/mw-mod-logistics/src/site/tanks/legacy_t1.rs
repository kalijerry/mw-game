//! 旧 T1 单罐在分格控制器接管前仍由储罐域保存。

use super::{BlockPos, FluidId, Tanks};

pub(super) const CAPACITY: u32 = 400_000;

impl Tanks {
    /// 工艺结构域读回后，允许四格控制器接管对应位置的旧 T1 存量。
    pub fn enable_legacy_t1_adoption(&mut self) {
        self.legacy_t1_ready = true;
    }

    /// 将旧罐交给确认可完整接收的控制器。拒收时原记录仍随储罐域保存。
    pub fn adopt_legacy_t1(&mut self, mut adopt: impl FnMut(BlockPos, FluidId, u32) -> bool) {
        if !self.legacy_t1_ready {
            return;
        }
        let tanks = &mut self.tanks;
        self.legacy_t1_positions.retain(|pos| {
            let tank = tanks.get(pos).expect("legacy position has a tank");
            let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
            if let Some((fluid, amount)) = tank.contents() {
                if !adopt(*pos, fluid, amount) {
                    return true;
                }
                let removed = tank.drain(amount);
                debug_assert_eq!(removed, Some((fluid, amount)));
            }
            drop(tank);
            tanks.remove(pos);
            false
        });
    }
}
