//! Regenerating area essence fields and the towers that draw from them.

/// One 64 × 64 area's essence field. All amounts are whole units; the field
/// settles once per full second, so any way of cutting time gives the same result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zone {
    /// Maximum stored essence amount.
    pub cap: u64,
    /// Currently stored essence amount.
    pub cur: u64,
    /// Essence regenerated per full second.
    pub regen_per_s: u64,
    carry_ms: u64,
}

/// A tower drawing `rate` per second from its zone into a flow tank.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tower {
    /// Maximum essence drawn per full second.
    pub rate: u64,
    /// Essence currently buffered in the tower tank.
    pub tank: u64,
    /// Maximum buffer capacity of the tower tank.
    pub tank_cap: u64,
}

impl Tower {
    /// Create an empty tower drawing `rate` per second into a tank of capacity `tank_cap`.
    pub fn new(rate: u64, tank_cap: u64) -> Tower {
        Tower {
            rate,
            tank: 0,
            tank_cap,
        }
    }
}

impl Zone {
    /// Create a full zone with capacity `cap` and regeneration rate `regen_per_s`.
    pub fn new(cap: u64, regen_per_s: u64) -> Zone {
        Zone {
            cap,
            cur: cap,
            regen_per_s,
            carry_ms: 0,
        }
    }

    /// Advance `dt_ms`. Each full second: regeneration joins the stored amount,
    /// towers in slice order take up to their rate (and tank space), then the
    /// rest is cut to `cap`. Partial seconds are kept for the next call.
    pub fn step(&mut self, dt_ms: u64, towers: &mut [Tower]) {
        let total = self.carry_ms + dt_ms;
        self.carry_ms = total % 1000;
        for _ in 0..total / 1000 {
            let mut pool = self.cur + self.regen_per_s;
            for t in towers.iter_mut() {
                let take = t.rate.min(pool).min(t.tank_cap - t.tank.min(t.tank_cap));
                t.tank += take;
                pool -= take;
            }
            self.cur = pool.min(self.cap);
        }
    }
}
