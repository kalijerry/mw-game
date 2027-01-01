//! 将压载泵和舱口操作转给载具所在的区域。
use super::{Body, Regions};
use mw_vehicle::{BallastControl, BallastStatus, Cell3};

impl Regions {
    pub fn set_ballast(&mut self, b: Body, control: BallastControl) -> bool {
        self.of_mut(b)
            .is_some_and(|r| r.physics.set_ballast(b.craft, control))
    }

    pub fn supply_pumps(&mut self, b: Body, power: f32) -> bool {
        let Some(r) = self.of_mut(b) else {
            return false;
        };
        r.physics.supply_pumps(b.craft, power);
        true
    }

    pub fn ballast_status(&self, b: Body) -> Option<BallastStatus> {
        self.of(b)?.physics.ballast_status(b.craft)
    }

    pub fn set_hatch(&mut self, b: Body, cell: Cell3, open: bool) -> bool {
        self.of_mut(b)
            .is_some_and(|r| r.physics.set_hatch(b.craft, cell, open))
    }

    pub fn is_hatch_open(&self, b: Body, cell: Cell3) -> bool {
        self.of(b)
            .is_some_and(|r| r.physics.is_hatch_open(b.craft, cell))
    }
}
