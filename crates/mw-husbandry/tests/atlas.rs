mod common;

use mw_genome::{Capacity, Climate, SiteView};
use mw_husbandry::{
    bee_atlas_all, bee_atlas_by_product, bee_atlas_entry, bee_cross_paths_for,
    check_bee_cross_site, check_bee_env, check_hive_env, BeeEnvInput, BeeEnvIssue, BeeRules, Hive,
    Mods, BEE_DATA,
};

struct BlockSite {
    climate: Climate,
    has_block: bool,
}

impl SiteView for BlockSite {
    fn climate(&self) -> Climate {
        self.climate
    }
    fn block_within(&self, _: &str, _: u8) -> bool {
        self.has_block
    }
    fn fluid_micro(&self, _: &str) -> u32 {
        0
    }
    fn region(&self) -> &str {
        "plain"
    }
}

#[test]
fn bee_env_reports_all_issues_and_mod_bonus() {
    let rules = common::rules();
    let q = common::queen(0, 0);
    let stats = rules.stats(&q.genome);
    let mods = Mods {
        yield_n: 2,
        temp: 1,
        ..Mods::default()
    };
    let site = BlockSite {
        climate: Climate { temp: 4, humid: 0 },
        has_block: false,
    };
    let required = [("base:flower_patch".to_owned(), 4)];
    let shortage = [("base:comb_honey".to_owned(), 1)];
    let report = check_bee_env(
        &rules,
        stats,
        &BeeEnvInput {
            has_queen: false,
            power_have: 10,
            power_need: 30,
            mods,
            site: &site,
            output_shortage: &shortage,
            required_blocks: &required,
        },
    );
    assert!(!report.ready);
    assert!(report.issues.contains(&BeeEnvIssue::NoQueen));
    assert!(report
        .issues
        .contains(&BeeEnvIssue::Power { have: 10, need: 30 }));
    assert!(report
        .issues
        .iter()
        .any(|i| matches!(i, BeeEnvIssue::BloomBlock { block, radius } if block == "base:flower_patch" && *radius == 4)));
    assert!(report
        .issues
        .iter()
        .any(|i| matches!(i, BeeEnvIssue::Space(_))));
    assert_eq!(
        report.yield_percent,
        stats.work_percent + mods.bonus_percent()
    );
    assert_eq!(report.cycle_ms, rules.cycle_ms);
}

#[test]
fn check_hive_env_matches_live_hive_state() {
    let rules = common::rules();
    let mut hive = Hive::industrial(1, 42, Mods::default()).expect("valid mods");
    let mut io = common::Io::default();
    let empty_report = check_hive_env(&hive, &rules, &io, &[]);
    assert!(!empty_report.ready);
    assert!(empty_report.issues.contains(&BeeEnvIssue::NoQueen));

    hive.insert_queen(common::queen(0, 0), &rules)
        .expect("insert queen");
    let ready_report = check_hive_env(&hive, &rules, &io, &[]);
    assert!(ready_report.ready, "got {:?}", ready_report.issues);

    io.power = 0;
    io.cap = Capacity(0);
    let stalled_report = check_hive_env(&hive, &rules, &io, &[]);
    assert!(!stalled_report.ready);
    assert!(stalled_report
        .issues
        .iter()
        .any(|i| matches!(i, BeeEnvIssue::Power { .. })));
}

#[test]
fn bee_atlas_is_single_source_with_built_in_rules() {
    let rules = BeeRules::from_json(BEE_DATA).expect("built-in bee data parses");
    let all = bee_atlas_all(&rules);
    assert_eq!(all.len(), rules.species.len());

    let site = BlockSite {
        climate: Climate { temp: 2, humid: 1 },
        has_block: false,
    };

    for entry in &all {
        let fetched = bee_atlas_entry(&rules, &entry.allele).expect("entry exists");
        assert_eq!(fetched, *entry);
        for p in &entry.products {
            let found = bee_atlas_by_product(&rules, &p.item);
            assert!(found.iter().any(|e| e.allele == entry.allele));
        }
        let paths = bee_cross_paths_for(&rules, &entry.allele);
        assert_eq!(paths, entry.cross_paths);
        for path in &paths {
            let rule = &rules.mutations.rules[path.rule_index];
            assert!(rule.matches(path.parents));
            assert_eq!(rule.result, path.result);
            assert_eq!(
                check_bee_cross_site(&rules, path, &site),
                rule.missing(&site)
            );
        }
    }
}
