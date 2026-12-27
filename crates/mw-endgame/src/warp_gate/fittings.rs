//! 门上装了什么、周围摆了什么，以及点亮后发远航的几个入口。

use super::voyage::Voyage;
use super::{Aids, WarpGateState, WarpSegment};

impl WarpGateState {
    /// 装上复合陶瓷轻结构段；结构段位置已占时返回 `false`。
    pub fn install_light_structure(&mut self) -> bool {
        let fresh = self.install_segment(WarpSegment::Structure);
        self.light |= fresh;
        fresh
    }

    /// 装的是不是轻结构段。
    pub fn is_light(&self) -> bool {
        self.light
    }

    /// 门周围摆着的工装。不进存档，宿主按世界里的方块随时更新。
    pub fn set_aids(&mut self, aids: Aids) {
        self.aids = aids;
    }

    /// 当前记下的工装。
    pub fn aids(&self) -> Aids {
        self.aids
    }

    /// 走样退下来、还没搬出去的分段。
    pub fn rework(&self) -> Vec<WarpSegment> {
        let all = WarpSegment::ALL.into_iter();
        all.filter(|s| self.rework & s.bit() != 0).collect()
    }

    /// 宿主把走样的分段搬进输出口之后销账。
    pub fn take_rework(&mut self, seg: WarpSegment) {
        self.rework &= !seg.bit();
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
