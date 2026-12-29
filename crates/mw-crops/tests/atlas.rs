mod common;

use mw_crops::{
    check_crop_cross_site, check_crop_env, crop_atlas_all, crop_atlas_by_produce, crop_atlas_entry,
    crop_cross_paths_for, nutrient_per_stage, stage_ms, yield_percent, CropEnvInput, CropEnvIssue,
};
use mw_genome::{Climate, SiteView};

struct MockSite {
    climate: Climate,
    block: Option<&'static str>,
}

impl SiteView for MockSite {
    fn climate(&self) -> Climate {
        self.climate
    }
    fn block_within(&self, block: &str, _: u8) -> bool {
        self.block == Some(block)
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}

#[test]
fn crop_env_ready_and_multipliers() {
    let table = common::table();
    let crop = 0;
    let def = &table.defs[crop as usize];
    let need = nutrient_per_stage(common::SEED.growth);
    let env = CropEnvInput {
        climate: Climate {
            temp: def.window.temp,
            humid: def.window.humid,
        },
        lit: true,
        watered: true,
        nutrient: need,
        below2: def.substrate.as_deref(),
        output_shortage: &[],
        pacing_percent: 80,
        yield_bonus_points: 20,
    };
    let report = check_crop_env(&table, crop, common::SEED, &env).expect("valid crop");
    assert!(report.ready, "expected ready, got {:?}", report.issues);
    assert_eq!(report.nutrient_need, need);
    assert_eq!(
        report.stage_ms,
        stage_ms(def.stage_ms, common::SEED.growth, 80)
    );
    assert_eq!(report.yield_percent, yield_percent(common::SEED.fruit) + 20);
}

#[test]
fn crop_env_collects_all_missing_issues() {
    let table = common::table();
    let (idx, def) = table
        .defs
        .iter()
        .enumerate()
        .find(|(_, d)| d.substrate.is_some())
        .or_else(|| table.defs.iter().enumerate().next())
        .expect("non-empty crop table");
    let bad_climate = Climate {
        temp: if def.window.temp >= 2 { 0 } else { 4 },
        humid: if def.window.humid >= 1 { 0 } else { 2 },
    };
    let shortage = vec![(def.produce.clone(), 3)];
    let env = CropEnvInput {
        climate: bad_climate,
        lit: false,
        watered: false,
        nutrient: 0,
        below2: Some("base:wrong_block"),
        output_shortage: &shortage,
        pacing_percent: 100,
        yield_bonus_points: 0,
    };
    let report = check_crop_env(&table, idx as u16, common::SEED, &env).expect("valid crop");
    assert!(!report.ready);
    assert!(report.issues.contains(&CropEnvIssue::Dark));
    assert!(report.issues.contains(&CropEnvIssue::Dry));
    assert!(report
        .issues
        .iter()
        .any(|i| matches!(i, CropEnvIssue::Nutrient { .. })));
    assert!(report
        .issues
        .iter()
        .any(|i| matches!(i, CropEnvIssue::OutputSpace(_))));
    if def.substrate.is_some() {
        assert!(report
            .issues
            .iter()
            .any(|i| matches!(i, CropEnvIssue::Substrate { .. })));
    }
}

#[test]
fn crop_atlas_matches_mutation_table_source() {
    let table = common::table();
    let all = crop_atlas_all(&table);
    assert_eq!(all.len(), table.defs.len());

    let site = MockSite {
        climate: common::TEMPERATE,
        block: None,
    };

    for entry in &all {
        let fetched = crop_atlas_entry(&table, &entry.id).expect("entry exists");
        assert_eq!(fetched, *entry);
        let by_prod = crop_atlas_by_produce(&table, &entry.produce);
        assert!(by_prod.iter().any(|e| e.id == entry.id));

        let paths = crop_cross_paths_for(&table, &entry.id);
        assert_eq!(paths, entry.cross_paths);
        for path in &paths {
            let rule = &table.mutations.rules[path.rule_index];
            assert!(rule.matches(path.parents));
            assert_eq!(rule.result, path.result);
            assert_eq!(
                check_crop_cross_site(&table, path, &site),
                rule.missing(&site)
            );
        }
    }
    assert!(check_crop_env(
        &table,
        u16::MAX,
        common::SEED,
        &CropEnvInput::basic(common::TEMPERATE, true, true, 100)
    )
    .is_none());
}
