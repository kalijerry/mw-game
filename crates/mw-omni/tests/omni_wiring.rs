//! Integration tests verifying `mw-omni` invariants across `Cushion`,
//! `Record`, `Refusal`, and wire-format serialization.

use std::collections::BTreeSet;

use mw_omni::{
    is_core, Cushion, Record, Refusal, COPY_COOLDOWN_MS, CORES, ITEM, MAX_INSERTED, SLOW_FALL,
};

#[test]
fn catalog_constants_and_core_lookup_boundaries() {
    assert!(!ITEM.is_empty());
    assert!(!is_core(ITEM));
    assert!(SLOW_FALL.is_finite() && SLOW_FALL > 0.0);
    assert_eq!(MAX_INSERTED, 2);
    assert_eq!(COPY_COOLDOWN_MS, 10 * 60 * 1000);
    assert_eq!(CORES.len(), 7);

    let mut unique = BTreeSet::new();
    for key in CORES {
        assert!(!key.is_empty());
        assert!(unique.insert(key), "duplicate core key: {key}");
        assert!(is_core(key));
    }

    for invalid in [
        "",
        "omni_core_",
        "OMNI_CORE_FACTORY",
        " omni_core_factory",
        "iron_ingot",
    ] {
        assert!(!is_core(invalid), "unexpected core match for {invalid:?}");
    }
}

#[test]
fn cushion_protects_until_landing_and_resets_cleanly() {
    let mut c = Cushion::default();
    assert!(!c.step(false, false));
    assert!(!c.step(false, true));

    // Carrying while airborne arms slow-fall cushioning across mid-air loss.
    assert!(c.step(true, true));
    assert!(c.step(false, true));
    assert!(c.step(false, true));
    // Landing step stays protected, subsequent jump without the item does not.
    assert!(c.step(false, false));
    assert!(!c.step(false, true));

    // Dropping on the ground grants no protection on the next airborne step.
    assert!(c.step(true, false));
    assert!(!c.step(false, true));

    // Re-acquiring mid-air immediately re-arms cushioning for the rest of the fall.
    assert!(c.step(true, true));
    assert!(c.step(false, false));
    assert!(!c.step(false, true));

    // Replaying the same sequence on a fresh instance yields identical results.
    let trace = [
        (false, true),
        (true, true),
        (false, true),
        (false, false),
        (false, true),
        (true, false),
        (false, true),
    ];
    let run = || {
        let mut state = Cushion::default();
        trace
            .into_iter()
            .map(|(carried, air)| state.step(carried, air))
            .collect::<Vec<_>>()
    };
    assert_eq!(run(), run());
}

#[test]
fn record_slot_limits_precedence_and_lifo_removal() {
    let mut r = Record::default();
    assert!(!r.can_copy());
    assert!(!r.can_vault());
    assert_eq!(r.remove(), Err(Refusal::Empty));
    assert_eq!(r.insert("not_a_core"), Err(Refusal::NotACore));

    assert_eq!(r.insert(CORES[0]), Ok(()));
    assert!(r.can_copy());
    assert!(!r.can_vault());
    assert_eq!(r.insert(CORES[0]), Err(Refusal::Duplicate));

    assert_eq!(r.insert(CORES[6]), Ok(()));
    assert!(r.can_copy());
    assert!(r.can_vault());

    // Capacity check runs before duplicate check, while non-core check runs first.
    assert_eq!(r.insert("not_a_core"), Err(Refusal::NotACore));
    assert_eq!(r.insert(CORES[0]), Err(Refusal::Full));
    assert_eq!(r.insert(CORES[1]), Err(Refusal::Full));

    // Removing revokes vault access immediately, then copy access when empty.
    assert_eq!(r.remove(), Ok(CORES[6]));
    assert!(r.can_copy());
    assert!(!r.can_vault());
    assert_eq!(r.remove(), Ok(CORES[0]));
    assert!(!r.can_copy());
    assert!(!r.can_vault());
    assert_eq!(r.remove(), Err(Refusal::Empty));
}

#[test]
fn copy_refusal_precedence_and_cooldown_boundaries() {
    let mut r = Record::default();

    // Locked takes precedence over forbidden keys and metadata flag.
    assert_eq!(r.copy(0, ITEM, true), Err(Refusal::Locked));
    assert_eq!(r.copy(0, CORES[0], false), Err(Refusal::Locked));

    r.insert(CORES[1]).unwrap();

    // Forbidden takes precedence over metadata flag.
    assert_eq!(r.copy(0, ITEM, true), Err(Refusal::Forbidden));
    for core in CORES {
        assert_eq!(r.copy(0, core, true), Err(Refusal::Forbidden));
    }

    assert_eq!(r.copy(0, "copper_ingot", true), Err(Refusal::HasData));

    let start = 5_000_u64;
    assert_eq!(r.copy(start, "copper_ingot", false), Ok(()));
    let ready = start + COPY_COOLDOWN_MS;

    // Cooldown rounds remaining milliseconds up to whole seconds.
    assert_eq!(
        r.copy(ready - 1, "copper_ingot", false),
        Err(Refusal::Cooling(1))
    );
    assert_eq!(
        r.copy(ready - 1_000, "copper_ingot", false),
        Err(Refusal::Cooling(1))
    );
    assert_eq!(
        r.copy(ready - 1_001, "copper_ingot", false),
        Err(Refusal::Cooling(2))
    );

    // Clock moving earlier than start caps reported wait at one full cooldown.
    assert_eq!(
        r.copy(0, "copper_ingot", false),
        Err(Refusal::Cooling(COPY_COOLDOWN_MS / 1000))
    );

    // Removing and re-inserting cores must not clear the cooldown.
    assert_eq!(r.remove(), Ok(CORES[1]));
    assert_eq!(r.copy(ready, "copper_ingot", false), Err(Refusal::Locked));
    assert_eq!(r.insert(CORES[4]), Ok(()));
    assert_eq!(
        r.copy(ready - 1, "copper_ingot", false),
        Err(Refusal::Cooling(1))
    );

    // Exact ready timestamp succeeds and starts a new cooldown window.
    assert_eq!(r.copy(ready, "copper_ingot", false), Ok(()));
    assert_eq!(
        r.copy(ready + 1, "copper_ingot", false),
        Err(Refusal::Cooling(COPY_COOLDOWN_MS / 1000))
    );
}

#[test]
fn copy_cooldown_saturates_at_u64_max() {
    let mut r = Record::default();
    r.insert(CORES[2]).unwrap();
    let near_max = u64::MAX - 10;
    assert_eq!(r.copy(near_max, "stone", false), Ok(()));
    assert_eq!(
        r.copy(u64::MAX - 1, "stone", false),
        Err(Refusal::Cooling(1))
    );
    assert_eq!(r.copy(u64::MAX, "stone", false), Ok(()));
}

#[test]
fn record_encode_decode_round_trip_and_stream_framing() {
    let mut empty = Record::default();
    let mut one = Record::default();
    one.insert(CORES[3]).unwrap();
    one.copy(42, "coal", false).unwrap();

    let mut two = Record::default();
    two.insert(CORES[0]).unwrap();
    two.insert(CORES[6]).unwrap();
    two.copy(u64::MAX - 5, "plank", false).unwrap();

    // Verify individual round-trips and exact byte lengths: 1 + count + 8.
    for (rec, expected_len) in [(&empty, 9usize), (&one, 10), (&two, 11)] {
        let mut buf = Vec::new();
        rec.encode(&mut buf);
        assert_eq!(buf.len(), expected_len);
        assert_eq!(Record::decode(&buf), Some((rec.clone(), expected_len)));
    }

    // Concatenated records plus trailing bytes frame strictly by consumed length.
    let mut stream = Vec::new();
    one.encode(&mut stream);
    two.encode(&mut stream);
    stream.extend_from_slice(&[0xAA, 0xBB]);

    let (mut decoded_one, used_one) = Record::decode(&stream).expect("first record");
    assert_eq!(decoded_one, one);
    assert_eq!(used_one, 10);

    let (decoded_two, used_two) = Record::decode(&stream[used_one..]).expect("second record");
    assert_eq!(decoded_two, two);
    assert_eq!(used_two, 11);

    // Ensure cooldown state survives round-trip identically.
    assert_eq!(
        decoded_one.copy(42 + COPY_COOLDOWN_MS - 1, "coal", false),
        Err(Refusal::Cooling(1))
    );
    assert_eq!(
        decoded_one
            .clone()
            .copy(42 + COPY_COOLDOWN_MS, "coal", false),
        Ok(())
    );

    // Mutating original does not affect decoded copy.
    empty.insert(CORES[1]).unwrap();
    assert!(!Record::decode(&[0, 0, 0, 0, 0, 0, 0, 0, 0])
        .unwrap()
        .0
        .can_copy());
}

#[test]
fn record_decode_rejects_malformed_inputs() {
    // Empty and truncated headers/timestamps.
    assert_eq!(Record::decode(&[]), None);
    assert_eq!(Record::decode(&[0]), None);
    assert_eq!(Record::decode(&[0, 1, 2, 3, 4, 5, 6, 7]), None);
    assert_eq!(Record::decode(&[1, 0, 0, 0, 0, 0, 0, 0, 0]), None);
    assert_eq!(Record::decode(&[2, 0, 1, 0, 0, 0, 0, 0, 0, 0]), None);

    // Slot count exceeding MAX_INSERTED.
    let mut too_many = vec![3, 0, 1, 2];
    too_many.extend_from_slice(&0_u64.to_le_bytes());
    assert_eq!(Record::decode(&too_many), None);

    // Out-of-range core index.
    let bad_index = CORES.len() as u8;
    let mut invalid_core = vec![1, bad_index];
    invalid_core.extend_from_slice(&0_u64.to_le_bytes());
    assert_eq!(Record::decode(&invalid_core), None);
}

#[test]
fn refusal_messages_are_non_empty_and_report_cooldown_seconds() {
    let cases = [
        Refusal::NotACore,
        Refusal::Full,
        Refusal::Duplicate,
        Refusal::Empty,
        Refusal::Locked,
        Refusal::Forbidden,
        Refusal::HasData,
    ];
    for refusal in cases {
        assert!(!refusal.message().is_empty());
    }
    let cooling = Refusal::Cooling(123).message();
    assert!(
        cooling.contains("123"),
        "expected seconds in message: {cooling:?}"
    );
}
