//! 从 `logistics_machine_covers` 拆出：`run`、`move_fluid`、`valid` 等。

use super::*;

pub(super) fn move_fluid(src: &mut Tank, dst: &mut Tank, budget: u32) -> u32 {
    let Some((fluid, have)) = src.contents() else {
        return 0;
    };
    let room = match dst.contents() {
        Some((f, _)) if f != fluid => return 0,
        _ => dst.space(),
    };
    let n = budget.min(have).min(room);
    let Some((f, ml)) = src.drain(n) else {
        return 0;
    };
    let put = dst.fill(f, ml).unwrap_or(0);
    debug_assert_eq!(put, ml, "room was checked first");
    put
}

impl PumpCover {
    /// Runs every tick due up to `until_ms`. Returns millilitres moved.
    pub fn run(&mut self, until_ms: u64, machine: &mut Tank, neighbour: &mut Tank) -> u32 {
        let mut moved = 0;
        while self.next_ms <= until_ms {
            self.next_ms += TICK_MS;
            let (src, dst) = match self.direction {
                Direction::Push => (&mut *machine, &mut *neighbour),
                Direction::Pull => (&mut *neighbour, &mut *machine),
            };
            let budget = pump_ml_per_second(self.tier) * TICK_MS as u32 / 1_000;
            moved += move_fluid(src, dst, budget);
        }
        moved
    }
}

impl MeterMode {
    /// The mode's number, at most [`METER_MAX`].
    pub fn valid(self) -> bool {
        match self {
            MeterMode::Keep(n) => n <= METER_MAX,
            MeterMode::TopUp(n) | MeterMode::Exact(n) => (1..=METER_MAX).contains(&n),
        }
    }

    /// Items one action moves, given what the source and target hold and the
    /// target's free room. Never more than [`METER_MAX`], never more than
    /// the source has or the target can take.
    pub fn plan(self, source_have: u32, target_have: u32, target_room: u32) -> u32 {
        let want = match self {
            MeterMode::TopUp(n) => n.saturating_sub(target_have),
            MeterMode::Exact(n) => {
                if source_have >= n && target_room >= n {
                    n
                } else {
                    0
                }
            }
            MeterMode::Keep(n) => source_have.saturating_sub(n),
        };
        want.min(METER_MAX).min(source_have).min(target_room)
    }
}

impl SignalReading {
    /// Strength 0 to 15. Scaled readings round down; an empty or zero-max
    /// reading is 0 and a full one is 15.
    pub fn strength(self) -> u8 {
        match self {
            SignalReading::Flag(on) => u8::from(on) * SIGNAL_MAX,
            SignalReading::Scaled { value, max } => {
                if max == 0 {
                    return 0;
                }
                let v = u64::from(value.min(max)) * u64::from(SIGNAL_MAX) / u64::from(max);
                v as u8
            }
        }
    }
}

impl ConfigCopier {
    /// Remembers `settings`, replacing what was held.
    pub fn copy(&mut self, settings: CoverSettings) {
        self.held = Some(settings);
    }

    /// Pastes onto a cover whose current settings are `target`. Returns the
    /// new settings, or `None` when nothing is held or the kind differs.
    pub fn paste(&self, target: &CoverSettings) -> Option<CoverSettings> {
        let held = self.held.as_ref()?;
        let same = std::mem::discriminant(held) == std::mem::discriminant(target);
        same.then(|| held.clone())
    }
}
