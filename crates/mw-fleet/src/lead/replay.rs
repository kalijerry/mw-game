//! 从服务端说的位置重走；离区域原点远了就换一片区域重来。
use super::ghost::Ghost;
use super::{Fix, Lead, Scene};
use crate::fleet::RATE;
use crate::ground::{loaded, WorldRef};
use crate::region::{Region, REACH};
use mw_motion::Pose;
use mw_world::BlockAccess;

impl Lead {
    /// 从服务端的位置起，把之后的按键重走一遍。
    pub(super) fn replay<W: BlockAccess + ?Sized>(
        &mut self,
        scene: &Scene<'_, W>,
        fixes: &[Fix],
        step: u64,
        truth: &Pose,
    ) {
        if self.last() < self.rest {
            return;
        }
        if self.own.is_none() {
            let berth = scene.fleet.berths.get(&self.key);
            let (Some(b), Some(space)) = (berth, scene.spaces.get(self.key)) else {
                return;
            };
            if !loaded(&WorldRef(scene.world), truth, b.bounds) {
                return;
            }
            if self.region.away(truth.at) >= REACH / 2.0 {
                self.relocate(truth.at);
            }
            // 修订号留到下一帧由 `fit` 核对。
            let as_is = (b.heading, u64::MAX);
            self.own = Ghost::build(&mut self.region, scene.catalog, space, as_is, truth);
        }
        let Some(own) = &mut self.own else { return };
        own.rewind(&mut self.region, step, truth);
        self.rewind_mates(fixes, step);
        self.redone = self.last();
        let after = self.past.iter().filter(|m| m.step > step);
        let turns: Vec<_> = after.map(|m| (m.step, m.controls)).collect();
        for (step, controls) in turns {
            self.step(scene, step, controls);
        }
    }

    /// 换到 `at` 附近的一片新区域，旁边的载具下一帧再放进来。
    fn relocate(&mut self, at: [f64; 3]) {
        self.mates.clear();
        let mut region = Region::new(1.0 / RATE as f32, self.region.physics.tune).around(at);
        self.env.apply(&mut region);
        self.region = region;
    }
}
