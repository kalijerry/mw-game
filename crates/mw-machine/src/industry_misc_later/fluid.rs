//! The multi-fluid port and vented gas.

use crate::industry_misc::tank::{CompartmentTank, TankError};

/// A multi-fluid port (t1 to t4) on a compartment tank: it reaches every cell
/// and picks the cell by the kind of fluid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultiPort {
    tier: u8,
}

impl MultiPort {
    /// A port of `tier`; `None` outside t1 to t4.
    pub fn new(tier: u8) -> Option<Self> {
        (1..=4).contains(&tier).then_some(Self { tier })
    }

    /// Block id of this port.
    pub fn block_id(&self) -> String {
        format!("base:port_fluid_multi_t{}", self.tier)
    }

    /// Puts `ml` of `fluid` into the cell the tank picks for it; returns the cell.
    pub fn store(
        &self,
        tank: &mut CompartmentTank,
        fluid: &str,
        ml: u64,
    ) -> Result<usize, TankError> {
        let cell = tank.reserve(fluid, ml)?;
        tank.fill(cell, ml)?;
        Ok(cell)
    }

    /// Takes up to `ml` of `fluid` from every cell that holds it, in cell order;
    /// returns what it took.
    pub fn take(&self, tank: &mut CompartmentTank, fluid: &str, ml: u64) -> u64 {
        let mut left = ml;
        let mut cell = 0;
        while let Some((held, _)) = tank.volumes(cell) {
            if tank.fluid(cell) == Some(fluid) {
                let part = held.min(left);
                if part > 0 && tank.drain(cell, part).is_ok() {
                    left -= part;
                }
            }
            cell += 1;
        }
        ml - left
    }
}

/// Vented gas such as oxygen, a loss line of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VentLoss {
    vented_ml: u64,
}

impl VentLoss {
    /// Restores a loss tracker from a saved cumulative volume.
    pub const fn from_vented_ml(vented_ml: u64) -> Self {
        Self { vented_ml }
    }

    /// Vents up to `ml` from `tank`; returns what left.
    pub fn vent(&mut self, tank: &mut u64, ml: u64) -> u64 {
        let out = ml.min(*tank);
        *tank -= out;
        self.vented_ml = self.vented_ml.saturating_add(out);
        out
    }

    /// Vents gas held above `keep_ml`, up to `max_step_ml`; returns what left.
    pub fn vent_step(&mut self, tank: &mut u64, keep_ml: u64, max_step_ml: u64) -> u64 {
        let excess = tank.saturating_sub(keep_ml);
        self.vent(tank, excess.min(max_step_ml))
    }

    /// Advances venting across `ticks` discrete steps of `rate_per_tick_ml`
    /// above `keep_ml`. Independent of step subdivision.
    pub fn vent_ticks(
        &mut self,
        tank: &mut u64,
        keep_ml: u64,
        rate_per_tick_ml: u64,
        ticks: u64,
    ) -> u64 {
        let budget = rate_per_tick_ml.saturating_mul(ticks);
        self.vent_step(tank, keep_ml, budget)
    }

    /// Vents up to `max_ml` of `fluid` from `tank` through `port`, recording
    /// the removed volume as vented loss.
    pub fn vent_from_tank(
        &mut self,
        port: &MultiPort,
        tank: &mut CompartmentTank,
        fluid: &str,
        max_ml: u64,
    ) -> u64 {
        let out = port.take(tank, fluid, max_ml);
        self.vented_ml = self.vented_ml.saturating_add(out);
        out
    }

    /// Total vented, in millilitres.
    pub fn vented_ml(&self) -> u64 {
        self.vented_ml
    }

    /// Returns the cumulative vented volume and resets the counter to zero.
    pub fn take_vented_ml(&mut self) -> u64 {
        std::mem::take(&mut self.vented_ml)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vent_step_respects_keep_threshold_and_step_cap() {
        let mut loss = VentLoss::default();
        let mut tank = 1_000u64;
        assert_eq!(loss.vent_step(&mut tank, 1_000, 300), 0);
        assert_eq!(loss.vent_step(&mut tank, 1_200, 300), 0);
        assert_eq!(loss.vent_step(&mut tank, 400, 250), 250);
        assert_eq!((tank, loss.vented_ml()), (750, 250));
        assert_eq!(loss.vent_step(&mut tank, 400, 500), 350);
        assert_eq!((tank, loss.vented_ml()), (400, 600));
    }

    #[test]
    fn vent_ticks_is_independent_of_subdivision() {
        let mut one_shot = VentLoss::default();
        let mut tank_a = 950u64;
        let out_a = one_shot.vent_ticks(&mut tank_a, 200, 60, 10);

        let mut stepped = VentLoss::default();
        let mut tank_b = 950u64;
        let mut out_b = 0u64;
        for _ in 0..10 {
            out_b += stepped.vent_step(&mut tank_b, 200, 60);
        }

        assert_eq!(out_a, 600);
        assert_eq!(out_a, out_b);
        assert_eq!(tank_a, tank_b);
        assert_eq!(one_shot.vented_ml(), stepped.vented_ml());
    }

    #[test]
    fn vent_saturates_and_resets_cleanly() {
        let mut loss = VentLoss::from_vented_ml(u64::MAX - 5);
        let mut tank = 100u64;
        assert_eq!(loss.vent(&mut tank, 20), 20);
        assert_eq!((tank, loss.vented_ml()), (80, u64::MAX));
        assert_eq!(loss.take_vented_ml(), u64::MAX);
        assert_eq!(loss.vented_ml(), 0);
    }

    #[test]
    fn vent_ticks_handles_budget_overflow() {
        let mut loss = VentLoss::default();
        let mut tank = 500u64;
        assert_eq!(loss.vent_ticks(&mut tank, 100, u64::MAX, 2), 400);
        assert_eq!((tank, loss.vented_ml()), (100, 400));
    }

    #[test]
    fn vent_from_tank_records_only_removed_fluid() {
        let port = MultiPort::new(2).unwrap();
        let mut tank = CompartmentTank::with_capacity(2, 500);
        port.store(&mut tank, "oxygen", 400).unwrap();
        port.store(&mut tank, "water", 300).unwrap();
        let mut loss = VentLoss::default();
        assert_eq!(loss.vent_from_tank(&port, &mut tank, "oxygen", 250), 250);
        assert_eq!(loss.vent_from_tank(&port, &mut tank, "oxygen", 500), 150);
        assert_eq!(loss.vent_from_tank(&port, &mut tank, "steam", 100), 0);
        assert_eq!(loss.vented_ml(), 400);
        assert_eq!(tank.volumes(1), Some((300, 0)));
    }
}
