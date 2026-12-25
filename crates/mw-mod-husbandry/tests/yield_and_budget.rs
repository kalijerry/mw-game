//! 畜牧产出周期、含矿蜂巢预算守恒与逐步/跳步推进一致性验收测试。

use mw_genome::Accum;
use mw_husbandry::{BeeRules, Pen};
use mw_mod_husbandry::{
    comb_candidates, comb_species, fence_capacity, min_energy_per_share, ore_comb_cycle_capped,
    pen_wild_herd, sampled_archive, settle_ethanol_micro, sim_pod_def, CombSite, HusbandryModule,
    HusbandrySnapshot, HusbandrySystem, LivestockKind, Mods, DAIRY_CYCLE_MS,
    ETHANOL_MICRO_PER_SHARE, FINES_CAP_ITEMS, FLEECE_CYCLE_MS, FOWL_CYCLE_MS, POD_CYCLE_MS,
    POD_MEDIUM_MICRO, POD_POWER_PER_S,
};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use std::collections::BTreeMap;

fn run_world(step_ms: Option<u64>, total_ms: u64) -> (u64, HusbandrySnapshot) {
    let mut w = ModuleSet::new()
        .add(HusbandryModule)
        .build(WorldConfig {
            seed: 42,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    let cmds = [
        "queen field shade",
        "apiary power 64",
        "apiary queen field shade",
        "adult dairy",
        "feed 480",
        "pod 128 300",
    ];
    for (i, text) in cmds.iter().enumerate() {
        let rev = w.snapshot::<HusbandrySnapshot>().unwrap().0;
        w.submit(RawCmd {
            target: mw_mod_husbandry::HUSBANDRY_ID.into(),
            player: 1,
            op: i as u64 + 1,
            expected_revision: rev,
            payload: text.as_bytes().to_vec(),
        })
        .unwrap();
    }
    match step_ms {
        None => {
            w.advance(total_ms).unwrap();
        }
        Some(step) => {
            let mut left = total_ms;
            while left > 0 {
                let d = left.min(step);
                w.advance(d).unwrap();
                left -= d;
            }
        }
    }
    (
        w.digest(),
        w.snapshot::<HusbandrySnapshot>().unwrap().1.clone(),
    )
}

#[test]
fn apiary_hive_and_pen_step_and_jump_match() {
    let total = 600_000;
    let (jump_digest, jump_snap) = run_world(None, total);
    let (step_digest, step_snap) = run_world(Some(7_500), total);
    let (fine_digest, fine_snap) = run_world(Some(1_000), total);
    assert_eq!(jump_digest, step_digest);
    assert_eq!(jump_digest, fine_digest);
    assert_eq!(jump_snap.outputs, step_snap.outputs);
    assert_eq!(jump_snap.energy, step_snap.energy);
    assert_eq!(jump_snap.progress, fine_snap.progress);
    assert_eq!(jump_snap.apiary, step_snap.apiary);
    assert_eq!(jump_snap.outputs["base:milk"], 2);
}

#[test]
fn creature_yield_rules_wire_cleanly() {
    assert_eq!(LivestockKind::Dairy.cycle_ms(), DAIRY_CYCLE_MS);
    assert_eq!(LivestockKind::Fleece.cycle_ms(), FLEECE_CYCLE_MS);
    assert_eq!(LivestockKind::Fowl.cycle_ms(), FOWL_CYCLE_MS);
    let pod = HusbandrySystem::creature_pod_spec();
    assert_eq!(pod, sim_pod_def());
    assert_eq!(pod.cycle_ms, POD_CYCLE_MS);
    assert_eq!(pod.power_w, POD_POWER_PER_S);
    assert_eq!(pod.medium_micro, POD_MEDIUM_MICRO);
    assert_eq!(fence_capacity(15), 3);
    let mut pen = Pen::new(4);
    assert!(pen_wild_herd(&mut pen, 0, 0).is_ok());
    assert!(pen_wild_herd(&mut pen, 0, 0).is_err());
    let archive = sampled_archive("base:test_mob", vec![]);
    assert_eq!(archive.id, "base:test_mob");
}

#[test]
fn ore_comb_budget_and_fines_cap_hold() {
    let sys = HusbandryModule::system(1).unwrap();
    let rules: &BeeRules = sys.bee_rules();
    let mut exact = BTreeMap::new();
    let mut too_high = BTreeMap::new();
    for s in &rules.species {
        for p in &s.products {
            if let Some(metal) = &p.metal {
                let floor = min_energy_per_share(
                    p.rate_milli,
                    p.cap_items.unwrap_or(1),
                    &[70, 100, 130, 170],
                    rules.cycle_ms,
                );
                exact.insert(metal.clone(), floor);
                too_high.insert(metal.clone(), floor + 1);
            }
        }
    }
    assert!(!exact.is_empty());
    assert!(sys.check_ore_comb_budget(&exact).is_ok());
    assert!(sys.check_ore_comb_budget(&too_high).is_err());
    assert!(sys.check_ore_comb_budget(&BTreeMap::new()).is_err());

    let mods = Mods {
        yield_n: 3,
        life: false,
        temp: 1,
        humid: 0,
        looped: false,
    };
    assert!(mods.validate().is_ok());
    assert_eq!(mods.bonus_percent(), 120);
    assert_eq!(mods.power_w(), 8 + 24 + 6);

    // 高模块倍率下含矿蜂巢每周期严格封顶 1 件碎粉且余数清零。
    let mut acc = Accum::default();
    let payout = ore_comb_cycle_capped(&mut acc, 1_000);
    assert_eq!(payout.items, FINES_CAP_ITEMS);
    assert_eq!(acc.rem, 0);
}

#[test]
fn late_comb_ethanol_mutation_and_milestone_work() {
    let ferment = comb_species("base:comb_ferment").unwrap();
    assert!(!ferment.is_wild());
    let site_dry = CombSite {
        humid: 1,
        nearby: &[],
        ethanol_quarters: 0,
    };
    assert!(comb_candidates("base:comb_fruit", "base:comb_sugar", &site_dry).is_empty());
    let site_ok = CombSite {
        humid: 1,
        nearby: &[],
        ethanol_quarters: 4,
    };
    assert!(
        comb_candidates("base:comb_fruit", "base:comb_sugar", &site_ok)
            .iter()
            .any(|s| s.id == "base:comb_ferment")
    );

    let left = settle_ethanol_micro(ferment, ETHANOL_MICRO_PER_SHARE + 123_456);
    assert_eq!(left, 123_456);

    let w = ModuleSet::new()
        .add(HusbandryModule)
        .build(WorldConfig::default())
        .unwrap();
    let snap = w.snapshot::<HusbandrySnapshot>().unwrap().1;
    assert!(!snap.milestone().target_met);
    assert_eq!(snap.milestone().functional_bee_count, 0);
}
