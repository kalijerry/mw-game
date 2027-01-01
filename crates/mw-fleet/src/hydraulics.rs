//! 交给当前负责载具的物理区域。舱口操作使用附着空间格坐标，随车头转到物理坐标。
use crate::fleet::{Fleet, State};
use crate::regions::Body;
use crate::{BallastControl, BallastStatus, SpaceKey};
use mw_vehicle::Cell3;
use mw_world::{coord, BlockPos};

impl Fleet {
    /// 为活动载具选择压载泵模式。冻结、镜像、缺少部件或指令无效时返回假。
    pub fn set_ballast(&mut self, key: SpaceKey, control: BallastControl) -> bool {
        self.live(key)
            .is_some_and(|id| self.physics.set_ballast(id, control))
    }

    /// 设置活动载具全部压载泵可用的总功率，持续到下次设置。负值和非有限值按零处理。
    /// 载具未在本地进行物理求解时返回假。
    pub fn supply_pumps(&mut self, key: SpaceKey, power: f32) -> bool {
        self.live(key)
            .is_some_and(|id| self.physics.supply_pumps(id, power))
    }

    /// 读取活动载具最近一步的压载水量、定深目标与泵功率。
    #[must_use]
    pub fn ballast_status(&self, key: SpaceKey) -> Option<BallastStatus> {
        self.physics.ballast_status(self.live(key)?)
    }

    fn hatch_cell(&self, key: SpaceKey, at: BlockPos) -> Option<(Body, Cell3)> {
        let berth = self.berths.get(&key)?;
        let State::Live(id) = berth.state else {
            return None;
        };
        // 先以原始格坐标验界，再缩到载具局部坐标并旋转。
        let (lo, hi) = berth.bounds;
        let p = [at.x, at.y, at.z];
        if !(0..3).all(|i| (coord(lo[i])..=coord(hi[i])).contains(&p[i])) {
            return None;
        }
        Some((id, berth.heading.turn(crate::ground::cell(at))))
    }

    /// 在活动载具的附着空间开闭指定外舱口。找不到通向水舱的外舱口时返回假。
    pub fn set_hatch(&mut self, key: SpaceKey, at: BlockPos, open: bool) -> bool {
        self.hatch_cell(key, at)
            .is_some_and(|(id, cell)| self.physics.set_hatch(id, cell, open))
    }

    /// 活动载具在附着空间的指定格是否为已开启的外舱口。
    #[must_use]
    pub fn is_hatch_open(&self, key: SpaceKey, at: BlockPos) -> bool {
        self.hatch_cell(key, at)
            .is_some_and(|(id, cell)| self.physics.is_hatch_open(id, cell))
    }
}
