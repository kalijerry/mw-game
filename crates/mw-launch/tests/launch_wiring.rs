//! 发射场跨模块接线测试：多台 64 位坐标路由、燃料守恒、轨道共享、坏档拒绝与确定性。

use mw_launch::{
    Cargo, Launches, LoadError, Model, Orbit, Phase, Pos, Scrapped, Stock, CAN_MS, COUNT_MS, TANK,
    TICK_MS,
};

const PAD_A: Pos = [10_000_000_000, -5_000_000_000, 10_000_000_000];
const PAD_B: Pos = [10_000_000_000, -5_000_000_000, 10_000_000_100];
const PAD_C: Pos = [10_000_000_000, -5_000_000_000, 9_999_999_900];
const UNKNOWN: Pos = [-9_000_000_000, 64, 9_000_000_000];

const ROCKET_ONCE: u32 = 20;
const ROCKET_REUSABLE: u32 = 21;
const BOOSTER: u32 = 22;
const PAYLOAD: u32 = 23;
const ROAD: u64 = 10;

fn base_models() -> Vec<Model> {
    let make = |rocket, booster| Model {
        cargo: None,
        rocket,
        cans: 4,
        mission_ms: 2_000,
        batches: 1,
        batch_gap_ms: 0,
        gains: vec![(PAYLOAD, 3)],
        booster,
    };
    vec![
        make(ROCKET_ONCE, None),
        make(ROCKET_REUSABLE, Some(BOOSTER)),
    ]
}

fn ready_site(models: Vec<Model>, at: Pos, tank: u64) -> Launches {
    let mut yard = Launches::new(models);
    yard.add_pad(at);
    yard.set_site(at, Some(ROAD), true);
    yard.refill(at, tank);
    yard
}

fn to_ignition(road: u64, cans: u64) -> u64 {
    road * TICK_MS + cans * CAN_MS + COUNT_MS + TICK_MS
}

fn bay_of(yard: &Launches, at: Pos, item: u32) -> u64 {
    yard.bay(at).get(&item).copied().unwrap_or(0)
}

#[test]
fn extreme_64bit_coords_route_ties_lexicographically_and_preserve_existing_pad() {
    let mut yard = Launches::new(base_models());
    yard.add_pad(PAD_B);
    yard.add_pad(PAD_A);
    yard.add_pad(PAD_C);
    assert_eq!(yard.pads().collect::<Vec<_>>(), vec![PAD_C, PAD_A, PAD_B]);

    yard.set_site(PAD_A, Some(ROAD), true);
    assert_eq!(yard.refill(PAD_A, 100), 100);
    yard.add_pad(PAD_A); // 重复登记不覆盖已有台。
    assert_eq!(yard.view(PAD_A).unwrap().tank, 100);
    assert_eq!(yard.view(PAD_A).unwrap().road, Some(ROAD));

    assert!(yard.roll_out(PAD_A, ROCKET_REUSABLE));
    yard.advance(to_ignition(ROAD, 4));
    let mut yard = Launches::load(base_models(), &yard.save()).unwrap();
    assert_eq!(yard.pads().collect::<Vec<_>>(), vec![PAD_C, PAD_A, PAD_B]);

    // 拆除起飞台后，PAD_B 与 PAD_C 等距，应落到字典序更小的 PAD_C。
    let scrapped = yard.remove_pad(PAD_A);
    assert_eq!(scrapped.cans, 96);
    assert!(scrapped.goods.is_empty());
    yard.advance(100_000);
    assert_eq!(bay_of(&yard, PAD_C, PAYLOAD), 3);
    assert_eq!(bay_of(&yard, PAD_C, BOOSTER), 1);
    assert_eq!(bay_of(&yard, PAD_B, PAYLOAD), 0);
    assert_eq!(bay_of(&yard, PAD_B, BOOSTER), 0);
}

#[test]
fn fuel_conserves_across_dry_tank_pause_scrap_and_road_changes() {
    let mut yard = ready_site(base_models(), PAD_A, 2);
    assert_eq!(yard.tank_room(PAD_A), TANK - 2);
    assert_eq!(yard.refill(PAD_A, u64::MAX), TANK - 2);
    assert_eq!((yard.tank_room(PAD_A), yard.refill(PAD_A, 10)), (0, 0));

    let mut dry = ready_site(base_models(), PAD_A, 2);
    assert!(dry.roll_out(PAD_A, ROCKET_ONCE));
    dry.set_site(PAD_A, Some(0), true); // road=0 钳制为 1。
    assert_eq!(dry.view(PAD_A).unwrap().road, Some(1));
    dry.advance(TICK_MS);
    assert_eq!(
        dry.phase(PAD_A),
        Some(Phase::Fuel {
            kind: 0,
            cans: 0,
            work: 0
        })
    );

    // 加满 2 罐后储罐归零，推进半罐时间不会扣油也不会推进罐数。
    dry.advance(2 * CAN_MS + CAN_MS / 2);
    assert_eq!(
        dry.phase(PAD_A),
        Some(Phase::Fuel {
            kind: 0,
            cans: 2,
            work: 0
        })
    );
    assert_eq!(dry.view(PAD_A).unwrap().tank, 0);

    let scrapped = dry.clone().remove_pad(PAD_A);
    assert_eq!(scrapped.cans, 2);
    assert_eq!(scrapped.goods.get(&ROCKET_ONCE).copied(), Some(1));

    assert_eq!(dry.refill(PAD_A, 2), 2);
    dry.advance(2 * CAN_MS + COUNT_MS + TICK_MS);
    assert!(matches!(dry.phase(PAD_A), Some(Phase::Climb { .. })));
    assert_eq!(dry.view(PAD_A).unwrap().tank, 0);
}

#[test]
fn rollout_freezes_when_road_removed_and_recovers_when_restored() {
    let mut yard = ready_site(base_models(), PAD_A, TANK);
    assert!(yard.roll_out(PAD_A, ROCKET_ONCE));
    yard.advance(3 * TICK_MS);
    yard.set_site(PAD_A, None, true);
    let frozen = yard.phase(PAD_A);
    yard.advance(5_000);
    assert_eq!(yard.phase(PAD_A), frozen);
    yard.set_site(PAD_A, Some(2), true);
    yard.advance(2 * TICK_MS);
    assert!(matches!(yard.phase(PAD_A), Some(Phase::Fuel { .. })));
}

#[test]
fn unknown_pad_and_invalid_inputs_are_safely_rejected() {
    let mut yard = ready_site(base_models(), PAD_A, 10);
    assert_eq!(yard.remove_pad(UNKNOWN), Scrapped::default());
    yard.set_site(UNKNOWN, Some(5), true);
    assert!(!yard.set_hold(UNKNOWN, true) && !yard.go(UNKNOWN));
    assert!(!yard.wants_rocket(UNKNOWN) && !yard.roll_out(UNKNOWN, ROCKET_ONCE));
    assert_eq!(yard.tank_room(UNKNOWN), 0);
    assert_eq!(yard.refill(UNKNOWN, 5), 0);
    assert_eq!(yard.collect(UNKNOWN, PAYLOAD, 5), 0);
    assert_eq!(yard.phase(UNKNOWN), None);
    assert_eq!(yard.view(UNKNOWN), None);
    assert_eq!(yard.bay(UNKNOWN), Stock::new());

    assert!(!yard.go(PAD_A) && yard.roll_out(PAD_A, ROCKET_ONCE) && !yard.go(PAD_A));
    assert_eq!(yard.collect(PAD_A, PAYLOAD, 5), 0);
    assert_eq!(yard.collect(PAD_A, PAYLOAD, 0), 0);
    assert!(yard.set_hold(PAD_A, false));

    let mut many: Vec<Model> = (0..257)
        .map(|i| Model {
            rocket: 1000 + i,
            ..base_models().remove(0)
        })
        .collect();
    many[256].rocket = 9999;
    assert!(ready_site(many.clone(), PAD_A, 10).roll_out(PAD_A, 1255));
    assert!(!ready_site(many, PAD_A, 10).roll_out(PAD_A, 9999));
}

#[test]
fn orbit_is_shared_across_pads_and_supply_validates_preconditions() {
    let process = Model {
        cargo: Some(Cargo::Process),
        rocket: 50,
        cans: 1,
        mission_ms: 0,
        batches: 0,
        batch_gap_ms: 0,
        gains: vec![(PAYLOAD, 2)],
        booster: None,
    };
    let mut yard = ready_site(vec![process], PAD_A, 10);
    yard.add_pad(PAD_B);
    yard.set_site(PAD_B, Some(ROAD), true);
    yard.refill(PAD_B, 10);

    assert!(!yard.supply(Cargo::Process));
    assert!(yard.supply(Cargo::Hub) && yard.supply(Cargo::Hub));
    assert!(!yard.view(PAD_A).unwrap().orbit.ready());
    assert!(yard.supply(Cargo::Grid) && yard.supply(Cargo::Air) && yard.supply(Cargo::Lab));
    assert!(yard.view(PAD_B).unwrap().orbit.ready() && !yard.supply(Cargo::Process));

    assert!(yard.roll_out(PAD_A, 50));
    yard.advance(to_ignition(ROAD, 1));
    assert_eq!(yard.view(PAD_A).unwrap().flights.len(), 1);
    yard.advance(10_000);
    assert_eq!(bay_of(&yard, PAD_A, PAYLOAD), 0);
    assert_eq!(yard.view(PAD_A).unwrap().flights.len(), 1);

    assert!(yard.supply(Cargo::Batteries) && yard.supply(Cargo::Water));
    let orbit = Orbit {
        modules: 15,
        power: 3,
        oxygen: 2,
    };
    assert_eq!(yard.view(PAD_B).unwrap().orbit, orbit);
    yard.advance(TICK_MS);
    assert_eq!(bay_of(&yard, PAD_A, PAYLOAD), 2);
    assert_eq!(yard.view(PAD_B).unwrap().orbit.power, 2);
    assert_eq!(yard.view(PAD_B).unwrap().orbit.oxygen, 1);
    assert_eq!(yard.collect(PAD_A, PAYLOAD, 2), 2);
    assert!(yard.bay(PAD_A).is_empty());
}

#[test]
fn corrupted_save_fields_are_rejected_with_error_display() {
    assert!(!LoadError.to_string().is_empty());
    let mut yard = ready_site(base_models(), PAD_A, 5);
    assert!(yard.roll_out(PAD_A, ROCKET_ONCE));
    yard.advance(to_ignition(ROAD, 4));
    let good = yard.save();

    let mut bad = good.clone();
    bad[0] = 99;
    assert_eq!(Launches::load(base_models(), &bad), Err(LoadError));

    let mut extra = good.clone();
    extra.push(0);
    assert_eq!(Launches::load(base_models(), &extra), Err(LoadError));

    let mut bad_orbit = good.clone();
    let modules_idx = bad_orbit.len() - 17;
    bad_orbit[modules_idx] = 16;
    assert_eq!(Launches::load(base_models(), &bad_orbit), Err(LoadError));

    let pos_len = (good.len() - (17 + 53 + 8 + 10 + 17)) / 2;
    let pad_start = 1 + 8 + 8 + pos_len;
    let mut bad_flag = good.clone();
    bad_flag[pad_start + 8] = 2;
    assert_eq!(Launches::load(base_models(), &bad_flag), Err(LoadError));

    let mut bad_phase = good.clone();
    bad_phase[pad_start + 11] = 5;
    assert_eq!(Launches::load(base_models(), &bad_phase), Err(LoadError));

    let mut dup = Launches::new(base_models()).save();
    dup[9..17].copy_from_slice(&2u64.to_le_bytes());
    let one_pad = &good[17..pad_start + 53];
    let mut dup_bytes = dup[..17].to_vec();
    dup_bytes.extend_from_slice(one_pad);
    dup_bytes.extend_from_slice(one_pad);
    dup_bytes.extend_from_slice(&0u64.to_le_bytes());
    dup_bytes.extend_from_slice(&[0; 17]);
    assert_eq!(Launches::load(base_models(), &dup_bytes), Err(LoadError));
}

#[test]
fn multi_pad_determinism_holds_across_step_partitions_and_save_reload() {
    let run = |steps: &[u64]| {
        let mut yard = ready_site(base_models(), PAD_A, TANK);
        yard.add_pad(PAD_B);
        yard.set_site(PAD_B, Some(ROAD + 3), true);
        yard.refill(PAD_B, TANK);
        assert!(yard.roll_out(PAD_A, ROCKET_ONCE));
        assert!(yard.roll_out(PAD_B, ROCKET_REUSABLE));
        for &dt in steps {
            yard.advance(dt);
            yard = Launches::load(base_models(), &yard.save()).unwrap();
        }
        yard
    };
    let total = to_ignition(ROAD + 3, 4) + 10_000;
    let a = run(&[total]);
    let mut steps = Vec::new();
    let mut left = total;
    while left > 0 {
        let chunk = left.min(137);
        steps.push(chunk);
        left -= chunk;
    }
    let b = run(&steps);
    assert_eq!(a, b);
    assert_eq!(a.save(), b.save());
}
