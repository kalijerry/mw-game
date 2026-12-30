//! 门周围摆了什么、走样件怎么销账，以及点亮后发远航的几个入口。

use super::voyage::Voyage;
use super::{Aids, SectorKind, Side, WarpGateState, WARP_POWER_TIER};

impl WarpGateState {
    /// 门周围摆着的工装。不进存档，宿主按世界里的方块随时更新。
    pub fn set_aids(&mut self, aids: Aids) {
        self.aids = aids;
        self.ring.staff(aids);
    }

    /// 当前记下的工装。
    pub fn aids(&self) -> Aids {
        self.aids
    }

    /// 上一次电网求解里没分到电的方位工位。不进存档，宿主每次求解后更新。
    pub fn set_starved(&mut self, sides: u8) {
        self.starved = sides;
    }

    /// 上一次电网求解里没分到电的方位掩码。
    pub fn starved(&self) -> u8 {
        self.starved
    }

    /// 环上各工位和合环后的点火各要多少电，供宿主分开向电网申请：供不起全部时能开几个开几个。
    pub fn loads(&self, grid_tier: u8) -> Vec<(Option<Side>, u64)> {
        if !self.ring.closed() && !self.voyage.running && grid_tier >= WARP_POWER_TIER {
            let each = Side::ALL
                .into_iter()
                .map(|side| (Some(side), self.ring.side_demand(side)));
            let mut loads: Vec<_> = each.filter(|l| l.1 > 0).collect();
            // 电不够时先保走到一半的工位：新开的等着不会退步。
            loads.sort_by_key(|&(side, _)| {
                let berth = side.and_then(|s| self.ring.berths[s as usize]);
                berth.is_none_or(|b| b.at_ms == 0)
            });
            return loads;
        }
        let need = self.power_demand(grid_tier);
        (need > 0).then_some((None, need)).into_iter().collect()
    }

    /// 走样退下来、还没搬出去的件数，按段型。
    pub fn rework(&self, kind: SectorKind) -> u8 {
        self.rework[kind as usize]
    }

    /// 宿主把一件走样件搬进输出口之后销账。
    pub fn take_rework(&mut self, kind: SectorKind) {
        let n = &mut self.rework[kind as usize];
        *n = n.saturating_sub(1);
    }

    /// 远航合同进度。
    pub fn voyage(&self) -> &Voyage {
        &self.voyage
    }

    /// 能不能发下一趟：点亮了、没有在路上的、还有燃料。
    pub fn can_depart(&self) -> bool {
        self.is_activated() && !self.voyage.running && self.fuel > 0
    }

    /// 合同货已经装船，烧一份燃料发船；发不了时返回 `false`。
    pub fn depart(&mut self) -> bool {
        if !self.can_depart() {
            return false;
        }
        self.fuel -= 1;
        self.voyage.running = true;
        true
    }

    /// 宿主搬走回货之后销账。
    pub fn take_returns(&mut self, particles: u32, ore: u32) {
        self.voyage.particles = self.voyage.particles.saturating_sub(particles);
        self.voyage.ore = self.voyage.ore.saturating_sub(ore);
    }
}
