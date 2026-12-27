//! The tide: a triangle curve driven by game time. Current flows both ways, so
//! output is zero at slack water and peaks twice in every cycle.

/// One full tide, ten minutes: flood and ebb of five minutes each.
pub const TIDE_MS: u64 = 600_000;
const HALF_MS: u64 = TIDE_MS / 2;

/// Current at game time `ms`, in thousandths of the peak.
pub fn tide_permille(ms: u64) -> u64 {
    let t = ms % HALF_MS;
    t.min(HALF_MS - t) * 2000 / HALF_MS
}
