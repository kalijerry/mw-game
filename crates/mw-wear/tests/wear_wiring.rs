//! Cross-module wiring tests for mw-wear covering save validation,
//! pack/expedition invariants, bedroll + floodlight night-skip energy,
//! and darkness/light/spawn coordination.
use mw_wear::{
    bag_slots, beam_cells, can_nest, display_light, energy_for_ms, hostile_may_spawn,
    lamp_power_per_s, light_at, majority_asleep, min_ambient, set_darkness, skip_to_morning,
    upgrade, wake_return, Ambient, Bag, BagTier, Cell, Darkness, Dir, Expedition, Lamp, Liquid,
    Roll, Sleeper, WearError, WearState, BEAM_LEN, EXPED_SLOTS, FILTER_MAX_KINDS, GRID_SIDE,
    REFUEL_ML, SPAWN_MAX_LIGHT, TANK_ML,
};

fn assert_invalid_decode<T: WearState + std::fmt::Debug>(bytes: &[u8]) {
    assert!(T::decode(bytes).is_err(), "expected decode failure");
}

fn with_version(json: &str) -> Vec<u8> {
    [&[1u8][..], json.as_bytes()].concat()
}

fn sleeper(id: u64, afk: bool, in_bed: bool) -> Sleeper {
    Sleeper { id, afk, in_bed }
}

fn empty_exp_json(slots_prefix: &str, tanks: &str) -> Vec<u8> {
    let mut slots = vec![slots_prefix];
    slots.extend(std::iter::repeat_n("null", EXPED_SLOTS - 1));
    with_version(&format!(
        r#"{{"slots":[{}],"tanks":{tanks},"owner":42}}"#,
        slots.join(",")
    ))
}

#[test]
fn wear_error_display_covers_all_variants() {
    assert!(!WearError::Full.to_string().is_empty());
    assert!(!WearError::TooMany.to_string().is_empty());
    assert!(!WearError::OnlyLower.to_string().is_empty());
    assert_eq!(WearError::NotAllowed("denied").to_string(), "denied");
    assert_eq!(WearError::Empty("dry").to_string(), "dry");
}

#[test]
fn save_decode_rejects_bad_version_syntax_and_unknown_fields() {
    let encoded = Bag::new(BagTier::Cloth).encode();
    assert_eq!(encoded[0], 1);
    assert_invalid_decode::<Bag>(&[]);
    for bad_ver in [0u8, 2, 255] {
        let mut altered = encoded.clone();
        altered[0] = bad_ver;
        assert_invalid_decode::<Bag>(&altered);
    }
    assert_invalid_decode::<Bag>(&[1, b'{', b'}']);
    assert_invalid_decode::<Expedition>(&with_version(
        r#"{"slots":[],"tanks":[null,null],"owner":1,"extra":true}"#,
    ));
    assert_invalid_decode::<Sleeper>(&with_version(
        r#"{"id":1,"afk":false,"in_bed":true,"extra":0}"#,
    ));
    assert_invalid_decode::<Roll>(&with_version(r#"{"placed_on_ground":true,"extra":0}"#));
    assert_invalid_decode::<Lamp>(&with_version(r#"{"tier":1,"on":true,"extra":0}"#));
}

#[test]
fn bag_validation_filter_dedup_upgrade_and_roll_coordination() {
    let mut bag = Bag::new(BagTier::Cloth);
    assert_eq!(bag.slots.len(), bag_slots(BagTier::Cloth) as usize);

    let mut dup_filter: Vec<String> = (0..FILTER_MAX_KINDS).map(|i| format!("k{i}")).collect();
    dup_filter.extend(["k0".into(), "k3".into()]);
    bag.set_filter(&dup_filter).unwrap();
    assert_eq!(bag.filter.len(), FILTER_MAX_KINDS);
    assert_eq!(
        bag.set_filter(&["k0".into(), String::new()]),
        Err(WearError::NotAllowed("物品标识为空"))
    );
    assert_eq!(bag.filter.len(), FILTER_MAX_KINDS);

    assert_eq!(bag.absorb("k0", 10, 0), (0, 10));
    assert_eq!(bag.absorb("k0", 50, 64), (50, 0));
    assert_eq!(bag.absorb("k0", 30, 64), (30, 0));
    assert_eq!(bag.slots[0], Some(("k0".into(), 64)));
    assert_eq!(bag.slots[1], Some(("k0".into(), 16)));

    for slot in bag.slots.iter_mut().filter(|s| s.is_none()) {
        *slot = Some(("k1".into(), 1));
    }
    assert!(
        Roll::unfold()
            .wake(bag.slots.iter().all(Option::is_some))
            .placed_on_ground
    );
    assert!(wake_return(true).placed_on_ground);

    bag.upgrade(BagTier::Leather).unwrap();
    assert_eq!(bag.slots.len(), bag_slots(BagTier::Leather) as usize);
    assert!(
        !Roll::unfold()
            .wake(bag.slots.iter().all(Option::is_some))
            .placed_on_ground
    );

    assert!(upgrade(BagTier::Cloth, BagTier::Reinforced, 9).is_ok());
    assert_eq!(
        upgrade(BagTier::Cloth, BagTier::Cloth, 0),
        Err(WearError::NotAllowed("只能升级背包"))
    );
    assert_eq!(
        upgrade(BagTier::Leather, BagTier::Reinforced, 37),
        Err(WearError::Full)
    );
    assert!(!can_nest(true) && can_nest(false));

    let mut bad_bag = bag.clone();
    bad_bag.slots[0] = Some(("k0".into(), 0));
    assert!(!bad_bag.valid());
    assert!(matches!(
        bad_bag.upgrade(BagTier::Reinforced),
        Err(WearError::NotAllowed(_))
    ));
    assert_invalid_decode::<Bag>(&bad_bag.encode());

    let mut dup_saved = bag.clone();
    dup_saved.filter = vec!["a".into(), "a".into()];
    assert!(!dup_saved.valid());
    assert_invalid_decode::<Bag>(&dup_saved.encode());

    let mut empty_id = bag.clone();
    empty_id.slots[0] = Some((String::new(), 1));
    assert!(!empty_id.valid());
    assert_invalid_decode::<Bag>(&empty_id.encode());

    let mut over_filter = bag;
    over_filter.filter = (0..FILTER_MAX_KINDS + 1).map(|i| format!("x{i}")).collect();
    assert!(!over_filter.valid());
    assert_invalid_decode::<Bag>(&over_filter.encode());
}

#[test]
fn expedition_tank_bounds_zero_fill_and_invalid_state() {
    assert_eq!(
        (EXPED_SLOTS, TANK_ML, REFUEL_ML, GRID_SIDE),
        (24, 8000, 1000, 3)
    );

    let mut exp = Expedition::new(42);
    assert_eq!(exp.tank(0), None);
    assert_eq!(exp.tank(2), None);
    assert!(matches!(
        exp.fill(2, Liquid::Water, 100),
        Err(WearError::NotAllowed(_))
    ));
    assert!(matches!(exp.refuel(2), Err(WearError::NotAllowed(_))));

    assert_eq!(exp.fill(0, Liquid::Fuel, 0), Ok(0));
    assert_eq!(exp.tank(0), None);
    assert!(exp.valid());

    assert_eq!(exp.fill(0, Liquid::Fuel, REFUEL_ML - 1), Ok(REFUEL_ML - 1));
    assert_eq!(exp.refuel(0), Err(WearError::Empty("燃油不足")));
    assert_eq!(exp.tank(0), Some((Liquid::Fuel, REFUEL_ML - 1)));

    assert_eq!(exp.fill(0, Liquid::Fuel, 1), Ok(1));
    assert_eq!(exp.refuel(0), Ok(REFUEL_ML));
    assert_eq!(exp.tank(0), None);
    assert!(exp.valid());

    assert_eq!(exp.fill(1, Liquid::Coolant, 500), Ok(500));
    assert_eq!(Expedition::decode(&exp.encode()).unwrap(), exp);

    assert_invalid_decode::<Expedition>(&empty_exp_json("null", r#"[["Fuel",8001],null]"#));
    assert_invalid_decode::<Expedition>(&empty_exp_json("null", r#"[["Water",0],null]"#));
    assert_invalid_decode::<Expedition>(&empty_exp_json(r#"["ore",0]"#, r#"[null,null]"#));
}

#[test]
fn majority_asleep_and_skip_to_morning_boundaries() {
    assert!(!majority_asleep(&[]));
    assert!(majority_asleep(&[sleeper(1, false, true)]));
    assert!(!majority_asleep(&[
        sleeper(1, false, true),
        sleeper(2, false, false)
    ]));
    assert!(majority_asleep(&[
        sleeper(1, false, true),
        sleeper(2, false, true),
        sleeper(3, false, false),
        sleeper(4, true, false),
    ]));

    assert_eq!(skip_to_morning(100, 0, 0), 0);
    assert_eq!(skip_to_morning(100, 1000, 1000), 0);
    assert_eq!(skip_to_morning(100, 1000, 1500), 0);
    assert_eq!(skip_to_morning(300, 1000, 300), 0);
    assert_eq!(skip_to_morning(2300, 1000, 300), 0);
    assert_eq!(skip_to_morning(2999, 1000, 300), 301);
    assert_eq!(skip_to_morning(1301, 1000, 300), 999);
}

#[test]
fn darkness_lamp_beam_and_spawn_coordination() {
    use Darkness::{Black, Dim, Standard};
    assert_eq!(set_darkness(Standard, Standard), Ok(Standard));
    assert_eq!(set_darkness(Standard, Black), Ok(Black));
    assert_eq!(set_darkness(Black, Dim), Err(WearError::OnlyLower));

    let origin = Cell { x: 0, y: 0, z: 0 };
    let lit = Lamp { tier: 2, on: true }.lit_cells(origin, Dir::East);
    assert_eq!(lit.len(), 15 * 9);
    for (cell, level) in &lit {
        let expected = light_at(15, cell.x as u32);
        assert_eq!(*level, expected);
        assert_eq!(display_light(*level, false), (*level).min(15));
        assert_eq!(display_light(*level, true), (*level).clamp(8, 15));
    }

    let (std_amb, dim_amb, blk_amb) = (min_ambient(Standard), min_ambient(Dim), min_ambient(Black));
    assert_eq!(
        std_amb,
        Ambient {
            outdoors: 4,
            caves: 2
        }
    );
    assert_eq!(
        dim_amb,
        Ambient {
            outdoors: 2,
            caves: 0
        }
    );
    assert_eq!(
        blk_amb,
        Ambient {
            outdoors: 0,
            caves: 0
        }
    );

    let at_threshold = light_at(15, u32::from(15 - SPAWN_MAX_LIGHT));
    assert_eq!(at_threshold, SPAWN_MAX_LIGHT);
    assert!(!hostile_may_spawn(at_threshold, std_amb.outdoors));
    assert!(hostile_may_spawn(at_threshold, std_amb.caves));
    assert!(hostile_may_spawn(at_threshold, dim_amb.outdoors));
    assert!(hostile_may_spawn(at_threshold, blk_amb.caves));
    assert!(!hostile_may_spawn(
        light_at(15, u32::from(14 - SPAWN_MAX_LIGHT)),
        blk_amb.caves
    ));

    assert_eq!((lamp_power_per_s(0), lamp_power_per_s(3)), (0, 0));
    assert_eq!((energy_for_ms(0, 60_000), energy_for_ms(3, 60_000)), (0, 0));
    for bad_tier in [0u8, 3, 255] {
        let bad_lamp = Lamp {
            tier: bad_tier,
            on: true,
        };
        assert!(!bad_lamp.valid());
        assert!(bad_lamp.lit_cells(origin, Dir::East).is_empty());
        assert_invalid_decode::<Lamp>(&bad_lamp.encode());
    }
}

#[test]
fn beam_bounds_and_skip_energy_determinism_across_steps() {
    let origin = Cell { x: 0, y: 0, z: 0 };
    assert!(beam_cells(origin, Dir::North, 0).is_empty());
    assert_eq!(
        beam_cells(origin, Dir::South, BEAM_LEN + 50),
        beam_cells(origin, Dir::South, BEAM_LEN)
    );

    let corner = Cell {
        x: i32::MAX,
        y: i32::MIN,
        z: 0,
    };
    let clipped = beam_cells(corner, Dir::East, 4);
    assert!(!clipped.is_empty() && clipped.len() < 4 * 9);

    let skip = skip_to_morning(900_000, 1_200_000, 300_000);
    for tier in [1u8, 2] {
        let whole = energy_for_ms(tier, skip);
        for step in [250u64, 1_000, 10_000, 60_000, skip] {
            let mut t = 0u64;
            let mut acc = 0u64;
            while t < skip {
                let next = (t + step).min(skip);
                acc += energy_for_ms(tier, next) - energy_for_ms(tier, t);
                t = next;
            }
            assert_eq!(acc, whole, "tier={tier} step={step}");
        }
        assert_eq!(whole, (skip / 1000) * u64::from(lamp_power_per_s(tier)));
    }
}
