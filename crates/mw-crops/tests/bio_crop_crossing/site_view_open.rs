//! 从 `bio_crop_crossing` 拆出：`site_view_open`、`mature`、`cross_probability_by_mature_neighbors` 等。

use super::*;

impl SiteView for Open {
    fn climate(&self) -> Climate {
        TEMPERATE
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        false
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        ""
    }
}

pub(super) fn mature(pos_id: u32) -> Mature {
    Mature {
        pos_id,
        crop: 0,
        traits: Traits {
            growth: 6,
            fruit: 15,
            resist: 0,
        },
    }
}

#[test]
fn cross_probability_by_mature_neighbors() {
    let t = table();
    let go = |n: u32, first_roll: u16| {
        let nb: Vec<_> = (1..=n).map(mature).collect();
        let mut r = SeqRoller::new(&[first_roll, 0, 0, 0, 5000, 5000, 5000]);
        try_cross(&t, &nb, &Open, &mut r).is_some()
    };
    // 3 株概率 1,500；2 株 1,000。
    assert!(go(3, 1499) && !go(3, 1500));
    assert!(go(2, 999) && !go(2, 1000));
    let mut none = SeqRoller::new(&[]);
    assert!(try_cross(&t, &[mature(1)], &Open, &mut none).is_none());
}

#[test]
fn cross_check_ticks_ignore_update_cadence() {
    assert_eq!(cross_checks_between(1_000, 1_000, 30_999), 0);
    assert_eq!(cross_checks_between(1_000, 1_000, 31_000), 1);
    assert_eq!(cross_checks_between(0, 0, 300_000), 10);
    let whole = cross_checks_between(7_000, 0, 200_000);
    let split: u64 = [(0, 5_000), (5_000, 77_777), (77_777, 200_000)]
        .iter()
        .map(|&(a, b)| cross_checks_between(7_000, a, b))
        .sum();
    assert_eq!((whole, split), (6, 6));
    assert_eq!(
        entry("base:crop_stick_double")["fields"]["cross_check_ms"],
        CROSS_CHECK_MS
    );
}

#[test]
fn sticks_and_planter_box_roles() {
    assert!(StickKind::Single.holds_crop() && !StickKind::Single.crosses());
    assert!(StickKind::Double.crosses() && !StickKind::Double.holds_crop());
    assert!(!StickKind::PlanterBox.crosses() && !StickKind::PlanterBox.automated());
    assert_eq!(
        entry("base:crop_stick_double")["fields"]["min_mature_neighbors"],
        2
    );
}

#[test]
fn farmland_water_tender_and_fertilizer() {
    assert_eq!(entry("base:farmland")["fields"]["nutrient_cap"], 100);
    assert!(water_in_range(4, 1, -4) && !water_in_range(5, 0, 0) && !water_in_range(0, 2, 0));
    assert!(is_moist(true, 0) && is_moist(false, 50) && !is_moist(false, 49));
    assert_eq!(fertilize(0, 1), 25);
    assert_eq!(fertilize(80, 1), 100);
    assert_eq!(entry("base:fertilizer")["fields"]["quarter_nutrient"], 25);
    // 照料器：半径 4，每秒耗电 2，养分低于 25 才补 1/4 份。
    let tf = &entry("base:tender_t1")["fields"];
    assert_eq!(
        (tf["radius"].as_i64(), tf["power_per_s"].as_u64()),
        (Some(4), Some(2))
    );
    assert!(tender_covers(4, -4, 4) && !tender_covers(5, 0, 0));
    assert_eq!(tender_energy_milli(5_000), 10_000);
    let mut soil = Soil { nutrient: 25 };
    let mut fert = 120;
    assert!(!soil.tend(&mut fert));
    soil.nutrient = 24;
    assert!(soil.tend(&mut fert));
    assert_eq!(soil.nutrient, 49);
}
