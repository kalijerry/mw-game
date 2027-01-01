//! Integration tests verifying `mw-fauna` catalog invariants and worldgen wiring.

use mw_fauna::{animal, animals, biome_at, herd_at, is_natural_ground, on_surface, roll};
use mw_worldgen::biome::Biome;
use mw_worldgen::climate::{ClimateSource, LatticeClimate};
use mw_worldgen::terrain::{HeightSource, LayeredTerrain};
use std::collections::{BTreeMap, BTreeSet};

const EXPECTED_GROUPS: [&str; 5] = [
    "hoofed",
    "predators",
    "small_beasts",
    "ground_birds",
    "shore_small",
];

const SURFACE_SAMPLES: [(u64, i64, i64); 6] = [
    (0, 0, 0),
    (7, 100, 100),
    (42, -128, -512),
    (u64::MAX, 1_000_000_000_000, -1_000_000_000_000),
    (123_456_789, i64::MAX / 4, i64::MIN / 4),
    (9_876_543_210, -987_654_321_012, 456_789_012_345),
];

#[test]
fn catalog_loads_all_groups_with_unique_valid_entries() {
    let table = animals();
    assert!(!table.is_empty(), "animal catalog must not be empty");

    let mut seen_kinds = BTreeSet::new();
    let mut seen_labels = BTreeSet::new();
    let mut seen_groups = BTreeSet::new();

    for entry in table {
        let key = entry
            .kind
            .strip_prefix("base:fauna_")
            .expect("kind must start with base:fauna_");
        assert!(!key.is_empty(), "kind suffix must not be empty");
        assert_eq!(
            entry.label_key,
            format!("play.fauna.{key}"),
            "label_key mismatch for {}",
            entry.kind
        );
        assert!(
            seen_kinds.insert(entry.kind.as_str()),
            "duplicate kind {}",
            entry.kind
        );
        assert!(
            seen_labels.insert(entry.label_key.as_str()),
            "duplicate label_key {}",
            entry.label_key
        );
        seen_groups.insert(entry.group);

        assert!(entry.half_width_mm > 0, "half_width_mm: {}", entry.kind);
        assert!(entry.height_mm > 0, "height_mm: {}", entry.kind);
        assert!(entry.speed_mm_s > 0, "speed_mm_s: {}", entry.kind);
        assert!(entry.herd > 0, "herd: {}", entry.kind);
        assert!(entry.weight > 0, "weight: {}", entry.kind);
        assert!(!entry.habitats.is_empty(), "habitats: {}", entry.kind);

        let mut unique_habitats: Vec<Biome> = Vec::new();
        for &biome in &entry.habitats {
            assert!(
                !unique_habitats.contains(&biome),
                "duplicate habitat {biome:?} in {}",
                entry.kind
            );
            unique_habitats.push(biome);
        }

        if let Some(shy_mm) = entry.shy_mm {
            assert!(shy_mm > 0, "shy_mm must be positive for {}", entry.kind);
        }
        for (drop_key, qty) in &entry.extras {
            assert!(!drop_key.is_empty(), "empty drop key for {}", entry.kind);
            assert!(*qty > 0, "zero drop qty for {drop_key} in {}", entry.kind);
        }
        assert!(!entry.zh.is_empty(), "missing zh name for {}", entry.kind);
        assert!(!entry.en.is_empty(), "missing en name for {}", entry.kind);
        assert_eq!(entry.colors.len(), 6, "color slots for {}", entry.kind);
        for slot in &entry.colors {
            assert!(!slot.is_empty(), "empty color slot for {}", entry.kind);
        }
    }

    let expected: BTreeSet<&str> = EXPECTED_GROUPS.into_iter().collect();
    assert_eq!(seen_groups, expected, "group set mismatch");
}

#[test]
fn catalog_order_and_lookup_stay_consistent() {
    let mut group_order = Vec::new();
    for entry in animals() {
        if group_order.last().copied() != Some(entry.group) {
            group_order.push(entry.group);
        }
        let found = animal(&entry.kind).expect("catalog entry must be found by kind");
        assert!(std::ptr::eq(found, entry), "lookup pointer mismatch");
    }
    assert_eq!(group_order, EXPECTED_GROUPS, "groups must stay contiguous");

    for invalid in [
        "",
        "base:",
        "base:fauna_",
        "fauna_wolf",
        "BASE:FAUNA_WOLF",
        "base:fauna_wolf ",
        "base:fauna_nonexistent",
        "base:player",
    ] {
        assert!(animal(invalid).is_none(), "unexpected hit for {invalid:?}");
    }
}

#[test]
fn roll_matches_exact_one_in_forty_residue() {
    let mut hits = 0_u64;
    for hash in 0..400_u64 {
        let expected = hash % 40 == 1;
        assert_eq!(roll(hash), expected, "roll mismatch at {hash}");
        if expected {
            hits += 1;
        }
    }
    assert_eq!(hits, 10);

    assert!(!roll(0));
    assert!(roll(1));
    assert_eq!(roll(u64::MAX), u64::MAX % 40 == 1);
    assert!(roll(1 | (12_345_u64 << 32)));
    assert!(!roll(2 | (12_345_u64 << 32)));
}

#[test]
fn herd_at_uses_high_bits_and_matches_exact_weights() {
    for (seed, x, z) in SURFACE_SAMPLES {
        let biome = biome_at(seed, x, z);
        let candidates: Vec<_> = animals()
            .iter()
            .filter(|a| a.habitats.contains(&biome))
            .collect();
        assert!(!candidates.is_empty(), "no fauna for {biome:?}");

        let total_weight: u32 = candidates.iter().map(|a| a.weight).sum();
        assert!(total_weight > 0);

        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        for n in 0..u64::from(total_weight) {
            let hash = (n << 32) | 1;
            let picked = herd_at(seed, x, z, hash).expect("must pick an animal");
            assert!(
                picked.habitats.contains(&biome),
                "{} does not live in {biome:?}",
                picked.kind
            );
            *counts.entry(picked.kind.as_str()).or_insert(0) += 1;
        }
        for candidate in &candidates {
            assert_eq!(
                counts.get(candidate.kind.as_str()).copied(),
                Some(candidate.weight),
                "weight mismatch for {} in {biome:?}",
                candidate.kind
            );
        }

        // Low 32 bits must not change the chosen species.
        let baseline = herd_at(seed, x, z, 3_u64 << 32).unwrap().kind.as_str();
        for low in [0_u64, 1, 39, 41, 0xFFFF_FFFF] {
            let picked = herd_at(seed, x, z, (3_u64 << 32) | low).unwrap();
            assert_eq!(picked.kind.as_str(), baseline);
        }

        // High-bit index wraps cleanly modulo total weight.
        let wrapped = herd_at(seed, x, z, u64::from(total_weight) << 32)
            .unwrap()
            .kind
            .as_str();
        let zero = herd_at(seed, x, z, 0).unwrap().kind.as_str();
        assert_eq!(wrapped, zero);
    }
}

#[test]
fn every_biome_has_species_and_predators_stay_rare() {
    for biome in Biome::ALL {
        assert!(
            animals().iter().any(|a| a.habitats.contains(&biome)),
            "biome {biome:?} has no fauna"
        );
    }

    let predators: Vec<_> = animals()
        .iter()
        .filter(|a| a.group == "predators")
        .collect();
    assert!(!predators.is_empty(), "predators group must exist");
    for predator in predators {
        assert_eq!(predator.weight, 1, "predator weight: {}", predator.kind);
    }

    for (seed, x, z) in SURFACE_SAMPLES {
        assert!(herd_at(seed, x, z, 0).is_some());
        assert!(herd_at(seed, x, z, u64::MAX).is_some());
    }
}

#[test]
fn biome_at_and_on_surface_match_worldgen_sources() {
    let climate = LatticeClimate::default();
    let terrain = LayeredTerrain::default();

    for (seed, x, z) in SURFACE_SAMPLES {
        assert_eq!(biome_at(seed, x, z), climate.biome(seed as i64, x, z));

        let top = terrain.surface(seed as i64, x, z);
        assert!(on_surface(seed, x, top.saturating_add(5), z));
        assert!(on_surface(seed, x, top, z));
        assert!(on_surface(seed, x, top - 3, z));
        assert!(!on_surface(seed, x, top - 4, z));
        assert!(!on_surface(seed, x, top - 20, z));
        assert!(!on_surface(seed, x, i64::MIN, z));
        assert!(on_surface(seed, x, i64::MAX, z));
    }
}

#[test]
fn is_natural_ground_accepts_known_surfaces_and_rejects_others() {
    for block in [
        "grass",
        "dirt",
        "snow",
        "red_sand",
        "gravel",
        "sand",
        "topsoil_loam",
        "base:grass",
        "base:dirt",
        "base:snow",
        "base:red_sand",
        "base:gravel",
        "base:sand",
        "base:topsoil_loam",
        "biome_surface_peat",
        "base:biome_surface_chalk",
        "biome_surface_",
    ] {
        assert!(is_natural_ground(block), "should accept {block:?}");
    }

    for block in [
        "",
        "base:",
        "stone",
        "base:stone",
        "water",
        "base:wood_plank",
        "other:grass",
        "base:base:grass",
        "GRASS",
        "grass ",
        "biome_surface",
    ] {
        assert!(!is_natural_ground(block), "should reject {block:?}");
    }
}

#[test]
fn selection_is_deterministic_across_repeated_calls() {
    let run = || -> Vec<(Biome, bool, bool, &'static str)> {
        SURFACE_SAMPLES
            .iter()
            .enumerate()
            .map(|(i, &(seed, x, z))| {
                let hash = (seed.wrapping_mul(31).wrapping_add(i as u64) << 32) | 1;
                let top = LayeredTerrain::default().surface(seed as i64, x, z);
                (
                    biome_at(seed, x, z),
                    on_surface(seed, x, top - 3, z),
                    roll(hash),
                    herd_at(seed, x, z, hash).unwrap().kind.as_str(),
                )
            })
            .collect()
    };

    assert_eq!(run(), run());
}
