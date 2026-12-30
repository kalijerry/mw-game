//! Fixed tick duration, rate budget scaling, and segment parameters for [`super::FluidLine`].

/// Fixed simulation tick duration for fluid lines, in milliseconds.
pub const TICK_MS: u64 = 50;
/// Budget units per millilitre: rate (ml/s) * 50 ms = rate / 20 ml.
pub(super) const UNIT: u32 = (1_000 / TICK_MS) as u32;

/// Volume capacity and flow-rate cap of a single fluid pipe segment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidSegment {
    /// Maximum volume held by this segment, in millilitres.
    pub capacity_ml: u32,
    /// Maximum throughput through this segment, in millilitres per second.
    pub rate_ml_per_s: u32,
}

impl FluidSegment {
    /// Material tier `t` pipe: `1000 * (t + 1)` ml, same cap per second.
    pub fn tier(t: u32) -> Self {
        let v = 1_000 * (t + 1);
        Self {
            capacity_ml: v,
            rate_ml_per_s: v,
        }
    }
}
