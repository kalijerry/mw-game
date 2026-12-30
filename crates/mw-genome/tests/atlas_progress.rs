use mw_genome::{
    compute_climate_shift, decode_breeding_hint, decode_catalog_progress, encode_breeding_hint,
    encode_catalog_progress, AtlasCodecError, BreedingHint, CatalogKind, CatalogProgress, Climate,
    DiscoveryState, EnvMiss, Window, ATLAS_PROGRESS_MAGIC, BREEDING_HINT_MAGIC,
};

#[test]
fn catalog_progress_roundtrip_and_monotonic_record() {
    let mut progress = CatalogProgress::new(CatalogKind::Bee);
    assert!(progress.record("amber_bee", DiscoveryState::Seen).unwrap());
    assert!(progress.record("copper_bee", DiscoveryState::Bred).unwrap());
    assert!(progress
        .record("quartz_bee", DiscoveryState::Harvested)
        .unwrap());

    // Monotonic: lower or equal state must not downgrade or report change.
    assert!(!progress.record("quartz_bee", DiscoveryState::Bred).unwrap());
    assert!(!progress.record("copper_bee", DiscoveryState::Bred).unwrap());
    assert!(progress
        .record("copper_bee", DiscoveryState::Harvested)
        .unwrap());
    assert_eq!(progress.counts(), (3, 2, 2));

    let encoded = encode_catalog_progress(&progress).unwrap();
    let decoded = decode_catalog_progress(&encoded).unwrap();
    assert_eq!(decoded, progress);
    // Deterministic canonical output.
    assert_eq!(encode_catalog_progress(&decoded).unwrap(), encoded);
}

#[test]
fn catalog_progress_merge_is_monotonic_and_checks_kind() {
    let mut a = CatalogProgress::new(CatalogKind::Crop);
    a.record("fiber_reed", DiscoveryState::Seen).unwrap();
    a.record("iron_wheat", DiscoveryState::Harvested).unwrap();

    let mut b = CatalogProgress::new(CatalogKind::Crop);
    b.record("fiber_reed", DiscoveryState::Bred).unwrap();
    b.record("iron_wheat", DiscoveryState::Seen).unwrap();
    b.record("resin_pod", DiscoveryState::Seen).unwrap();

    assert_eq!(a.merge_from(&b).unwrap(), 2);
    assert_eq!(a.state_of("fiber_reed"), Some(DiscoveryState::Bred));
    assert_eq!(a.state_of("iron_wheat"), Some(DiscoveryState::Harvested));
    assert_eq!(a.state_of("resin_pod"), Some(DiscoveryState::Seen));

    let bees = CatalogProgress::new(CatalogKind::Bee);
    assert!(matches!(
        a.merge_from(&bees),
        Err(AtlasCodecError::KindMismatch {
            expected: CatalogKind::Crop,
            actual: CatalogKind::Bee,
        })
    ));
}

#[test]
fn catalog_progress_rejects_corrupt_and_non_canonical_wire() {
    let mut progress = CatalogProgress::new(CatalogKind::Crop);
    progress.record("a_crop", DiscoveryState::Seen).unwrap();
    progress.record("b_crop", DiscoveryState::Bred).unwrap();
    let valid = encode_catalog_progress(&progress).unwrap();

    // Bad magic.
    let mut bad_magic = valid.clone();
    bad_magic[0] ^= 0xff;
    assert_eq!(
        decode_catalog_progress(&bad_magic),
        Err(AtlasCodecError::BadMagic)
    );

    // Unknown version.
    let mut bad_ver = valid.clone();
    bad_ver[ATLAS_PROGRESS_MAGIC.len()] = 99;
    assert_eq!(
        decode_catalog_progress(&bad_ver),
        Err(AtlasCodecError::UnknownVersion(99))
    );

    // Unknown catalog kind.
    let mut bad_kind = valid.clone();
    bad_kind[ATLAS_PROGRESS_MAGIC.len() + 1] = 7;
    assert_eq!(
        decode_catalog_progress(&bad_kind),
        Err(AtlasCodecError::UnknownCatalogKind(7))
    );

    // Trailing bytes.
    let mut trailing = valid.clone();
    trailing.push(0);
    assert!(matches!(
        decode_catalog_progress(&trailing),
        Err(AtlasCodecError::Wire(_))
    ));

    // Truncated stream.
    let truncated = &valid[..valid.len() - 1];
    assert!(matches!(
        decode_catalog_progress(truncated),
        Err(AtlasCodecError::Wire(_))
    ));

    // Invalid IDs.
    assert!(matches!(
        progress.record("", DiscoveryState::Seen),
        Err(AtlasCodecError::InvalidId(_))
    ));
    assert!(matches!(
        progress.record("bad\nid", DiscoveryState::Seen),
        Err(AtlasCodecError::InvalidId(_))
    ));
    assert!(matches!(
        progress.record(" lead_space", DiscoveryState::Seen),
        Err(AtlasCodecError::InvalidId(_))
    ));

    // Non-sorted IDs in wire format must fail.
    let mut unsorted = Vec::new();
    unsorted.extend_from_slice(&ATLAS_PROGRESS_MAGIC);
    unsorted.push(1);
    unsorted.push(CatalogKind::Crop as u8);
    unsorted.extend_from_slice(&2u32.to_le_bytes());
    unsorted.extend_from_slice(&6u32.to_le_bytes());
    unsorted.extend_from_slice(b"z_crop");
    unsorted.push(DiscoveryState::Seen as u8);
    unsorted.extend_from_slice(&6u32.to_le_bytes());
    unsorted.extend_from_slice(b"a_crop");
    unsorted.push(DiscoveryState::Seen as u8);
    assert_eq!(
        decode_catalog_progress(&unsorted),
        Err(AtlasCodecError::UnsortedOrDuplicateId("a_crop".to_owned()))
    );
}

#[test]
fn breeding_hint_roundtrip_and_validation() {
    let window = Window {
        temp: 3,
        temp_tol: 1,
        humid: 1,
        humid_tol: 0,
    };
    let with_bloom =
        BreedingHint::new("ember_bee", window, Some("base:cinder_flower".into()), 4).unwrap();
    let encoded = encode_breeding_hint(&with_bloom).unwrap();
    assert_eq!(&encoded[..4], &BREEDING_HINT_MAGIC);
    assert_eq!(decode_breeding_hint(&encoded).unwrap(), with_bloom);

    let no_bloom = BreedingHint::new("plain_crop", window, None, 0).unwrap();
    let encoded_plain = encode_breeding_hint(&no_bloom).unwrap();
    assert_eq!(decode_breeding_hint(&encoded_plain).unwrap(), no_bloom);

    // Invalid window ranges.
    let bad_window = Window {
        temp: 5,
        temp_tol: 0,
        humid: 1,
        humid_tol: 0,
    };
    assert!(matches!(
        BreedingHint::new("hot_bee", bad_window, None, 0),
        Err(AtlasCodecError::InvalidWindow(_))
    ));

    // Inconsistent bloom block / radius pairs.
    assert!(matches!(
        BreedingHint::new("ember_bee", window, Some("base:flower".into()), 0),
        Err(AtlasCodecError::InvalidBloomCondition { radius: 0, .. })
    ));
    assert!(matches!(
        BreedingHint::new("ember_bee", window, None, 3),
        Err(AtlasCodecError::InvalidBloomCondition {
            block: None,
            radius: 3
        })
    ));

    // Invalid bloom flag tag in wire stream.
    let mut bad_tag = encoded_plain;
    let last = bad_tag.len() - 1;
    bad_tag[last] = 2;
    assert_eq!(
        decode_breeding_hint(&bad_tag),
        Err(AtlasCodecError::InvalidTag(2))
    );
}

#[test]
fn climate_shift_always_lands_inside_valid_window() {
    for temp in 0..=4u8 {
        for temp_tol in 0..=2u8 {
            for humid in 0..=2u8 {
                for humid_tol in 0..=1u8 {
                    let window = Window {
                        temp,
                        temp_tol,
                        humid,
                        humid_tol,
                    };
                    for cur_t in 0..=4u8 {
                        for cur_h in 0..=2u8 {
                            let current = Climate {
                                temp: cur_t,
                                humid: cur_h,
                            };
                            let hint = compute_climate_shift(window, current);
                            assert_eq!(hint.in_range, window.check(current).is_ok());
                            assert_eq!(
                                hint.target_climate,
                                current.shifted(hint.temp_delta, hint.humid_delta)
                            );
                            assert!(window.check(hint.target_climate).is_ok());
                        }
                    }
                }
            }
        }
    }

    let window = Window {
        temp: 3,
        temp_tol: 0,
        humid: 1,
        humid_tol: 0,
    };
    let shift = compute_climate_shift(window, Climate { temp: 1, humid: 2 });
    assert!(!shift.in_range);
    assert_eq!(shift.temp_delta, 2);
    assert_eq!(shift.humid_delta, -1);
    assert_eq!(
        shift.misses,
        vec![EnvMiss::TempLow(2), EnvMiss::HumidHigh(1)]
    );
}
