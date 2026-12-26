//! Materials, machine components and hand tools of the industry core (group
//! `industry-materials-8`).
//!
//! Pure integer rules with no clock of their own: molten portions, the ten base
//! materials, what each component tier grants a machine, and the two hand tools'
//! batch counts. Where the design gives no number (powder returned as loss, port
//! throughput, base station count) nothing is modelled here; see the shard README.

/// Millilitres in one molten portion, the middle state of smelting and casting.
pub const MOLTEN_PORTION_ML: u32 = 120;
/// Highest component tier (`t1`..`t7`).
pub const MAX_COMPONENT_TIER: u8 = 7;
/// Most extra work stations a control board can add above the base count.
pub const MAX_EXTRA_STATIONS: u8 = 2;
/// Ingots one hammer batch takes.
pub const HAMMER_INGOTS_PER_BATCH: u32 = 3;
/// Plates one hammer batch gives.
pub const HAMMER_PLATES_PER_BATCH: u32 = 2;
/// Ingots the file turns into one rod.
pub const FILE_INGOTS_PER_ROD: u32 = 1;

/// Static facts of one base material.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialSpec {
    /// Short key; the shard id is `material:<key>`.
    pub key: &'static str,
    /// Processing tier (加工档).
    pub process_tier: u8,
    /// Hardness on the design's scale.
    pub hardness: u8,
    /// Whether the material conducts electricity.
    pub conductive: bool,
    /// True for alloys, false for pure metals.
    pub alloy: bool,
}

const fn m(
    key: &'static str,
    process_tier: u8,
    hardness: u8,
    conductive: bool,
    alloy: bool,
) -> MaterialSpec {
    MaterialSpec {
        key,
        process_tier,
        hardness,
        conductive,
        alloy,
    }
}

/// The ten metals and alloys of this group, in design order.
pub const MATERIALS: [MaterialSpec; 10] = [
    m("copper", 0, 2, true, false),
    m("tin", 0, 1, true, false),
    m("lead", 0, 1, false, false),
    m("zinc", 1, 3, false, false),
    m("bronze", 1, 4, false, true),
    m("iron", 1, 5, false, false),
    m("gold", 1, 2, true, false),
    m("silver", 1, 2, true, false),
    m("nickel", 2, 4, false, false),
    m("steel", 2, 6, false, true),
];

/// Looks a material up by its short key.
pub fn material(key: &str) -> Option<&'static MaterialSpec> {
    MATERIALS.iter().find(|s| s.key == key)
}

/// Millilitres held by `portions` molten portions.
pub fn portions_to_ml(portions: u32) -> u64 {
    u64::from(portions) * u64::from(MOLTEN_PORTION_ML)
}

/// Whole portions in `ml` millilitres, and the millilitres left over.
pub fn ml_to_portions(ml: u64) -> (u64, u32) {
    let unit = u64::from(MOLTEN_PORTION_ML);
    (ml / unit, (ml % unit) as u32)
}

/// Equipment level a casing of `casing_tier` gives, which is also the highest
/// supply tier the machine accepts. Tiers above `t7` count as `t7`.
pub fn casing_supply_cap(casing_tier: u8) -> u8 {
    casing_tier.min(MAX_COMPONENT_TIER)
}

/// Extra parallel stations from a control board: one per tier above the device
/// level, at most [`MAX_EXTRA_STATIONS`].
pub fn extra_stations(board_tier: u8, device_level: u8) -> u8 {
    board_tier
        .saturating_sub(device_level)
        .min(MAX_EXTRA_STATIONS)
}

/// Whether a drive of `drive_tier` unlocks the overclock mode: it must be at
/// least one tier above the device.
pub fn overclock_unlocked(drive_tier: u8, device_level: u8) -> bool {
    drive_tier > device_level
}

/// Percent added to processing speed per drive tier above the device level.
pub const OVERCLOCK_SPEED_STEP_PCT: u32 = 50;
/// Percent added to power draw per drive tier above the device level.
pub const OVERCLOCK_POWER_STEP_PCT: u32 = 100;

/// Deterministic overclock multiplier plan derived from drive and device tiers.
///
/// The step percentages are integer rules pending final balance tuning in the
/// shard design notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OverclockPlan {
    /// Whether overclocking is unlocked (`drive_tier > device_level`).
    pub unlocked: bool,
    /// Drive tiers above `device_level`, clamped to [`MAX_COMPONENT_TIER`].
    pub extra_tiers: u8,
    /// Speed multiplier in percent (`100` = 1x).
    pub speed_percent: u32,
    /// Power draw multiplier in percent (`100` = 1x).
    pub power_percent: u32,
}

impl OverclockPlan {
    /// Unmodified 1x baseline plan used when overclock is not unlocked.
    pub const fn baseline() -> Self {
        Self {
            unlocked: false,
            extra_tiers: 0,
            speed_percent: 100,
            power_percent: 100,
        }
    }

    /// Applies the speed multiplier to `base_duration_ms` with ceiling integer
    /// division and saturation so non-zero durations never collapse to zero.
    pub fn scale_duration_ms(&self, base_duration_ms: u64) -> u64 {
        if base_duration_ms == 0 {
            return 0;
        }
        let speed = u128::from(self.speed_percent.max(1));
        let scaled = (u128::from(base_duration_ms) * 100).div_ceil(speed);
        scaled.max(1).min(u128::from(u64::MAX)) as u64
    }

    /// Applies the power multiplier to `base_power` with ceiling integer
    /// division and saturation.
    pub fn scale_power(&self, base_power: u64) -> u64 {
        let scaled = (u128::from(base_power) * u128::from(self.power_percent)).div_ceil(100);
        scaled.min(u128::from(u64::MAX)) as u64
    }
}

/// Computes the deterministic overclock plan for a machine with `device_level`
/// and a drive of `drive_tier`. Falls back to the 1x baseline when locked.
pub fn compute_overclock(drive_tier: u8, device_level: u8) -> OverclockPlan {
    if !overclock_unlocked(drive_tier, device_level) {
        return OverclockPlan::baseline();
    }
    let extra_tiers = drive_tier
        .saturating_sub(device_level)
        .min(MAX_COMPONENT_TIER);
    let steps = u32::from(extra_tiers);
    OverclockPlan {
        unlocked: true,
        extra_tiers,
        speed_percent: 100 + steps * OVERCLOCK_SPEED_STEP_PCT,
        power_percent: 100 + steps * OVERCLOCK_POWER_STEP_PCT,
    }
}

/// Tier of pressing and forming processes an actuator of `actuator_tier` can run.
pub fn forming_tier(actuator_tier: u8) -> u8 {
    actuator_tier.min(MAX_COMPONENT_TIER)
}

/// Result of working a stack of ingots by hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandCraft {
    /// Whole batches (or rods) made.
    pub batches: u32,
    /// Finished pieces made.
    pub made: u32,
    /// Ingots not used.
    pub ingots_left: u32,
}

/// Hammering `ingots`: every 3 ingots make 2 plates. The wear returned as powder
/// is not specified by the design and is not counted here.
pub fn hammer_plates(ingots: u32) -> HandCraft {
    let batches = ingots / HAMMER_INGOTS_PER_BATCH;
    HandCraft {
        batches,
        made: batches * HAMMER_PLATES_PER_BATCH,
        ingots_left: ingots % HAMMER_INGOTS_PER_BATCH,
    }
}

/// Filing `ingots` into rods: 1 ingot makes 1 rod.
pub fn file_rods(ingots: u32) -> HandCraft {
    let rods = ingots / FILE_INGOTS_PER_ROD;
    HandCraft {
        batches: rods,
        made: rods,
        ingots_left: ingots - rods * FILE_INGOTS_PER_ROD,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compute_overclock_falls_back_to_baseline_when_locked() {
        for (drive, device) in [(0, 0), (1, 1), (2, 3), (3, 3), (7, 7)] {
            let plan = compute_overclock(drive, device);
            assert_eq!(plan, OverclockPlan::baseline());
            assert!(!plan.unlocked);
            assert_eq!(plan.extra_tiers, 0);
            assert_eq!(plan.scale_duration_ms(1_000), 1_000);
            assert_eq!(plan.scale_power(250), 250);
        }
    }

    #[test]
    fn compute_overclock_scales_speed_and_power_monotonically() {
        let mut prev = OverclockPlan::baseline();
        for extra in 1..=MAX_COMPONENT_TIER {
            let plan = compute_overclock(extra, 0);
            assert!(plan.unlocked);
            assert_eq!(plan.extra_tiers, extra);
            assert_eq!(plan.speed_percent, 100 + u32::from(extra) * 50);
            assert_eq!(plan.power_percent, 100 + u32::from(extra) * 100);
            assert!(plan.speed_percent > prev.speed_percent);
            assert!(plan.power_percent > prev.power_percent);
            // Total energy per batch (power / speed) grows with extra tiers.
            let prev_energy_lhs = u128::from(prev.power_percent) * u128::from(plan.speed_percent);
            let next_energy_lhs = u128::from(plan.power_percent) * u128::from(prev.speed_percent);
            assert!(next_energy_lhs > prev_energy_lhs);
            prev = plan;
        }
    }

    #[test]
    fn compute_overclock_clamps_extreme_delta_and_saturates_math() {
        let plan = compute_overclock(u8::MAX, 0);
        assert!(plan.unlocked);
        assert_eq!(plan.extra_tiers, MAX_COMPONENT_TIER);
        assert_eq!(plan.speed_percent, 450);
        assert_eq!(plan.power_percent, 800);

        assert_eq!(plan.scale_duration_ms(0), 0);
        assert_eq!(plan.scale_duration_ms(1), 1);
        assert_eq!(plan.scale_duration_ms(u64::MAX), 4_099_276_460_824_344_804);
        assert_eq!(plan.scale_power(u64::MAX), u64::MAX);

        let one_up = compute_overclock(4, 3);
        assert_eq!(one_up.scale_duration_ms(1_000), 667);
        assert_eq!(one_up.scale_power(30), 60);
    }
}
