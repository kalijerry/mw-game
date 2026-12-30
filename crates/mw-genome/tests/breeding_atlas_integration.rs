//! 资源作物与产材蜜蜂图鉴进度、开花条件及温湿度育种提示的跨模块集成测试。

use mw_genome::{
    compute_climate_shift, decode_breeding_hint, decode_catalog_progress, encode_breeding_hint,
    encode_catalog_progress, validate_bio_id, validate_window, AtlasCodecError, BreedingHint,
    CatalogKind, CatalogProgress, Climate, DiscoveryState, EnvMiss, Window, ATLAS_PROGRESS_MAGIC,
    ATLAS_PROGRESS_VERSION, BREEDING_HINT_MAGIC, BREEDING_HINT_VERSION, MAX_HUMID_LEVEL,
    MAX_ID_BYTES, MAX_TEMP_LEVEL,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
struct SpeciesReadiness {
    species_id: String,
    state: Option<DiscoveryState>,
    climate_misses: Vec<EnvMiss>,
    temp_delta: i8,
    humid_delta: i8,
    missing_bloom: Option<(String, u8)>,
}

impl SpeciesReadiness {
    fn is_ready(&self) -> bool {
        self.climate_misses.is_empty() && self.missing_bloom.is_none()
    }
}

fn win(temp: u8, temp_tol: u8, humid: u8, humid_tol: u8) -> Window {
    Window {
        temp,
        temp_tol,
        humid,
        humid_tol,
    }
}

fn evaluate_atlas_readiness(
    progress: &CatalogProgress,
    hints: &[BreedingHint],
    climate: Climate,
    available_blooms: &[(&str, u8)],
) -> Vec<SpeciesReadiness> {
    let mut by_id: BTreeMap<&str, &BreedingHint> = BTreeMap::new();
    for hint in hints {
        by_id.entry(hint.species_id.as_str()).or_insert(hint);
    }
    by_id
        .into_values()
        .map(|hint| {
            let shift = hint.evaluate_climate(climate);
            let missing_bloom = hint.bloom_block.as_ref().and_then(|block| {
                let satisfied = available_blooms
                    .iter()
                    .any(|(name, dist)| *name == block.as_str() && *dist <= hint.bloom_radius);
                if satisfied {
                    None
                } else {
                    Some((block.clone(), hint.bloom_radius))
                }
            });
            SpeciesReadiness {
                species_id: hint.species_id.clone(),
                state: progress.state_of(&hint.species_id),
                climate_misses: shift.misses,
                temp_delta: shift.temp_delta,
                humid_delta: shift.humid_delta,
                missing_bloom,
            }
        })
        .collect()
}

#[test]
fn empty_atlas_counts_merge_and_wire_roundtrip() {
    let mut crops = CatalogProgress::new(CatalogKind::Crop);
    let bees = CatalogProgress::new(CatalogKind::Bee);
    assert_eq!(crops.counts(), (0, 0, 0));
    assert_eq!(bees.counts(), (0, 0, 0));
    assert_eq!(crops.state_of("copper_reed"), None);

    let other_empty = CatalogProgress::new(CatalogKind::Crop);
    assert_eq!(crops.merge_from(&other_empty).unwrap(), 0);
    assert_eq!(
        crops.merge_from(&bees),
        Err(AtlasCodecError::KindMismatch {
            expected: CatalogKind::Crop,
            actual: CatalogKind::Bee,
        })
    );

    let crop_wire = encode_catalog_progress(&crops).unwrap();
    assert_eq!(crop_wire.len(), 10);
    assert_eq!(&crop_wire[..4], &ATLAS_PROGRESS_MAGIC);
    assert_eq!(crop_wire[4], ATLAS_PROGRESS_VERSION);
    assert_eq!(crop_wire[5], CatalogKind::Crop as u8);
    assert_eq!(&crop_wire[6..10], &0u32.to_le_bytes());
    assert_eq!(decode_catalog_progress(&crop_wire).unwrap(), crops);
    assert_eq!(
        decode_catalog_progress(&encode_catalog_progress(&bees).unwrap()).unwrap(),
        bees
    );
}

#[test]
fn duplicate_discovery_idempotency_and_deterministic_ordering() {
    let mut forward = CatalogProgress::new(CatalogKind::Bee);
    assert!(forward.record("amber_bee", DiscoveryState::Seen).unwrap());
    assert!(forward.record("frost_bee", DiscoveryState::Bred).unwrap());
    assert!(forward
        .record("quartz_bee", DiscoveryState::Harvested)
        .unwrap());

    // 重复或更低阶段均幂等，不改变计数与字节流。
    let baseline = encode_catalog_progress(&forward).unwrap();
    assert!(!forward.record("amber_bee", DiscoveryState::Seen).unwrap());
    assert!(!forward.record("frost_bee", DiscoveryState::Seen).unwrap());
    assert!(!forward.record("quartz_bee", DiscoveryState::Bred).unwrap());
    assert_eq!(forward.counts(), (3, 2, 1));
    assert_eq!(encode_catalog_progress(&forward).unwrap(), baseline);

    // 逆序插入后仍产生完全一致的有序映射与规范二进制流。
    let mut reverse = CatalogProgress::new(CatalogKind::Bee);
    assert!(reverse
        .record("quartz_bee", DiscoveryState::Harvested)
        .unwrap());
    assert!(reverse.record("frost_bee", DiscoveryState::Bred).unwrap());
    assert!(reverse.record("amber_bee", DiscoveryState::Seen).unwrap());
    assert_eq!(reverse, forward);
    assert_eq!(encode_catalog_progress(&reverse).unwrap(), baseline);

    // 单调合并具备幂等性并保持字典序。
    let mut delta = CatalogProgress::new(CatalogKind::Bee);
    delta
        .record("amber_bee", DiscoveryState::Harvested)
        .unwrap();
    delta.record("zinc_bee", DiscoveryState::Seen).unwrap();
    assert_eq!(forward.merge_from(&delta).unwrap(), 2);
    assert_eq!(forward.merge_from(&delta).unwrap(), 0);
    assert_eq!(forward.counts(), (4, 3, 2));

    let keys: Vec<&str> = forward.entries.keys().map(String::as_str).collect();
    assert_eq!(keys, ["amber_bee", "frost_bee", "quartz_bee", "zinc_bee"]);
    let merged_wire = encode_catalog_progress(&forward).unwrap();
    assert_eq!(decode_catalog_progress(&merged_wire).unwrap(), forward);
}

#[test]
fn crop_and_bee_atlas_pipeline_diagnoses_climate_and_bloom() {
    let mut crops = CatalogProgress::new(CatalogKind::Crop);
    crops.record("copper_reed", DiscoveryState::Seen).unwrap();
    crops.record("iron_wheat", DiscoveryState::Bred).unwrap();

    let hints = vec![
        BreedingHint::new(
            "iron_wheat",
            win(2, 0, 1, 0),
            Some("base:sun_blossom".into()),
            3,
        )
        .unwrap(),
        BreedingHint::new(
            "copper_reed",
            win(3, 1, 2, 0),
            Some("base:mist_fern".into()),
            2,
        )
        .unwrap(),
        // 重复 ID 的提示应去重并按字典序稳定输出。
        BreedingHint::new("copper_reed", win(1, 0, 0, 0), None, 0).unwrap(),
        BreedingHint::new("resin_pod", win(4, 1, 0, 1), None, 0).unwrap(),
    ];

    let site_climate = Climate { temp: 1, humid: 1 };
    let blooms = [("base:sun_blossom", 2u8), ("base:mist_fern", 5u8)];
    let report = evaluate_atlas_readiness(&crops, &hints, site_climate, &blooms);

    let ids: Vec<&str> = report.iter().map(|r| r.species_id.as_str()).collect();
    assert_eq!(ids, ["copper_reed", "iron_wheat", "resin_pod"]);
    assert_eq!(
        ids.iter().copied().collect::<BTreeSet<_>>().len(),
        ids.len()
    );

    // copper_reed：温湿度均不足且伴生花超出检测半径 (5 > 2)。
    let copper = &report[0];
    assert_eq!(copper.state, Some(DiscoveryState::Seen));
    assert!(!copper.is_ready());
    assert_eq!(
        copper.climate_misses,
        vec![EnvMiss::TempLow(1), EnvMiss::HumidLow(1)]
    );
    assert_eq!((copper.temp_delta, copper.humid_delta), (1, 1));
    assert_eq!(copper.missing_bloom, Some(("base:mist_fern".into(), 2)));

    // iron_wheat：仅温度低 1 档，开花条件已满足。
    let iron = &report[1];
    assert_eq!(iron.state, Some(DiscoveryState::Bred));
    assert_eq!(iron.climate_misses, vec![EnvMiss::TempLow(1)]);
    assert_eq!(iron.missing_bloom, None);

    // resin_pod：未发现物种，无开花要求，仅温度低 2 档。
    let resin = &report[2];
    assert_eq!(resin.state, None);
    assert_eq!(resin.climate_misses, vec![EnvMiss::TempLow(2)]);
    assert_eq!(resin.missing_bloom, None);

    // 应用建议平移后应落入目标窗口，且二次评估平移增量为零。
    for hint in &hints[..2] {
        let shift = hint.evaluate_climate(site_climate);
        assert!(hint.window.check(shift.target_climate).is_ok());
        let after = hint.evaluate_climate(shift.target_climate);
        assert!(after.in_range);
        assert_eq!((after.temp_delta, after.humid_delta), (0, 0));
    }

    // 所有提示独立编码往返后完全一致。
    for hint in &hints {
        let wire = encode_breeding_hint(hint).unwrap();
        assert_eq!(&wire[..4], &BREEDING_HINT_MAGIC);
        assert_eq!(wire[4], BREEDING_HINT_VERSION);
        assert_eq!(decode_breeding_hint(&wire).unwrap(), *hint);
    }
}

#[test]
fn boundary_validation_out_of_range_climate_and_wire_errors() {
    // 越界温湿度窗口参数均应被拒绝。
    let invalid_windows = [
        win(MAX_TEMP_LEVEL + 1, 0, 0, 0),
        win(0, MAX_TEMP_LEVEL + 1, 0, 0),
        win(0, 0, MAX_HUMID_LEVEL + 1, 0),
        win(0, 0, 0, MAX_HUMID_LEVEL + 1),
    ];
    for w in invalid_windows {
        assert_eq!(validate_window(w), Err(AtlasCodecError::InvalidWindow(w)));
    }

    // 越界当前气候输入会被钳制到有效等级区间并落在目标窗口内。
    let target = win(MAX_TEMP_LEVEL, 0, MAX_HUMID_LEVEL, 0);
    let clamped_shift = compute_climate_shift(target, Climate { temp: 9, humid: 7 });
    assert!(clamped_shift.in_range);
    assert_eq!(clamped_shift.target_climate, Climate { temp: 4, humid: 2 });
    assert_eq!(
        (clamped_shift.temp_delta, clamped_shift.humid_delta),
        (0, 0)
    );

    // 开花条件边界：缺方块但半径非零、有方块但半径为零、最大合法半径。
    assert!(matches!(
        BreedingHint::new("oak_bee", target, None, 1),
        Err(AtlasCodecError::InvalidBloomCondition {
            block: None,
            radius: 1
        })
    ));
    assert!(matches!(
        BreedingHint::new("oak_bee", target, Some("base:oak_flower".into()), 0),
        Err(AtlasCodecError::InvalidBloomCondition { radius: 0, .. })
    ));
    let max_radius_hint =
        BreedingHint::new("oak_bee", target, Some("base:oak_flower".into()), u8::MAX).unwrap();
    let max_wire = encode_breeding_hint(&max_radius_hint).unwrap();
    assert_eq!(decode_breeding_hint(&max_wire).unwrap(), max_radius_hint);

    // ID 字节长度边界。
    assert!(validate_bio_id(&"a".repeat(MAX_ID_BYTES)).is_ok());
    assert!(matches!(
        validate_bio_id(&"a".repeat(MAX_ID_BYTES + 1)),
        Err(AtlasCodecError::InvalidId(_))
    ));
    assert!(matches!(
        BreedingHint::new("oak_bee", target, Some(" bad ".into()), 1),
        Err(AtlasCodecError::InvalidId(_))
    ));

    // 图鉴线格式拒绝重复 ID。
    let mut dup_wire = Vec::new();
    dup_wire.extend_from_slice(&ATLAS_PROGRESS_MAGIC);
    dup_wire.push(ATLAS_PROGRESS_VERSION);
    dup_wire.push(CatalogKind::Bee as u8);
    dup_wire.extend_from_slice(&2u32.to_le_bytes());
    for _ in 0..2 {
        dup_wire.extend_from_slice(&6u32.to_le_bytes());
        dup_wire.extend_from_slice(b"a_hive");
        dup_wire.push(DiscoveryState::Seen as u8);
    }
    assert_eq!(
        decode_catalog_progress(&dup_wire),
        Err(AtlasCodecError::UnsortedOrDuplicateId("a_hive".to_owned()))
    );
}
