//! 农牧后期规则、温室逐步/跳步一致与五项通关里程碑一次性结算存档保留验收测试。

use mw_genome::Climate;
use mw_mod_farm::{
    boil_glue, braid_rope, churn, cross_checks_between, evaluate_agri_victory, fertilize,
    greenhouse_array_spec, icebox_use, later_seed_bag, later_seed_sources, meal_class,
    ore_substrate_matches, probe_bands, protein_for_biomass, scanner_reads, strain_output,
    swine_cull, tender_covers_pos, transplant_wild, water_in_range_pos, AgriVictoryInput,
    AgriVictoryState, FarmModule, FarmSnapshot, GreenhouseSnapshot, GreenhouseStationModule,
    MealClass, Pos, TreeSlot, TreeSlotKind, WildKind, DEFERRED_DESIGN_ITEMS, FARM_ID,
    GREENHOUSE_STATION_ID, HYBRID_TRAIT_SUM_MIN, MIN_FEAST_DISHES, MIN_FUNCTIONAL_BEES,
};
use mw_runtime::{BlockPos, MemoryStore, ModuleSet, RawCmd, System, WorldConfig};

fn run_greenhouse(step_ms: Option<u64>, total_ms: u64) -> (u64, FarmSnapshot) {
    let mut w = ModuleSet::new()
        .add(GreenhouseStationModule)
        .build(WorldConfig {
            seed: 13,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    let cmds = [
        "place 0 0 0 4",
        "choose 0 0 0 base:crop_wheat",
        "supply 0 0 0 100 10000",
        "shift 0 0 0 1 0",
        "store 0 0 0 greenhouse_module_growth_t3 1",
        "plant 0 0 0",
    ];
    for (i, text) in cmds.iter().enumerate() {
        let rev = w.snapshot::<GreenhouseSnapshot>().unwrap().0;
        w.submit(RawCmd {
            target: GREENHOUSE_STATION_ID.into(),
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
    let view = &w.snapshot::<GreenhouseSnapshot>().unwrap().1[&BlockPos::new(0, 0, 0)];
    (w.digest(), view.farm.clone())
}

#[test]
fn greenhouse_step_and_jump_match_and_array_spec_valid() {
    let total = 300_000;
    let (jd, js) = run_greenhouse(None, total);
    let (sd, ss) = run_greenhouse(Some(5_000), total);
    assert_eq!(jd, sd);
    assert_eq!(js, ss);
    let spec = js.array_spec().unwrap();
    assert_eq!(spec.tier, 4);
    assert_eq!(spec.total_slots, 32);
    assert_eq!(spec.max_shift, 2);
    assert_eq!(spec.shift_steps, 1);
    assert_eq!(
        spec.power_w,
        greenhouse_array_spec(4, js.slots.len(), 1).unwrap().power_w
    );
}

#[test]
fn agri_rules_modules_wire_cleanly() {
    assert!(!DEFERRED_DESIGN_ITEMS.is_empty());
    assert_eq!(cross_checks_between(0, 0, 90_000), 3);
    assert_eq!(fertilize(80, 2), 100);
    assert!(water_in_range_pos(
        Pos::new(10, 64, 10),
        Pos::new(14, 65, 10)
    ));
    assert!(!water_in_range_pos(
        Pos::new(10, 64, 10),
        Pos::new(15, 64, 10)
    ));
    assert!(tender_covers_pos(Pos::new(0, 0, 0), Pos::new(4, -4, 2)));
    assert!(!tender_covers_pos(Pos::new(0, 0, 0), Pos::new(5, 0, 0)));

    assert!(ore_substrate_matches(
        "base:crop_ore_iron",
        Some("base:ore_iron")
    ));
    assert!(!ore_substrate_matches(
        "base:crop_ore_iron",
        Some("base:stone")
    ));
    assert!(ore_substrate_matches("base:crop_wheat", None));

    assert_eq!(transplant_wild(WildKind::BerryBush).item, "base:seed_berry");
    assert_eq!(braid_rope(7), (2, 1));
    assert_eq!(boil_glue(3), 3);
    assert!(later_seed_bag("coffee", mw_crops::WILD_TRAITS).is_ok());
    assert!(later_seed_sources("coffee").is_some());
    assert_eq!(meal_class(10), MealClass::Feast);
    assert_eq!(probe_bands(Climate { temp: 2, humid: 1 }), ("温", "常"));
    assert!(scanner_reads("bee_colony"));
    let mut tree = TreeSlot::new(TreeSlotKind::Orchard);
    assert!(tree.plant("apple", true, 4).is_ok());
    assert_eq!(swine_cull(true).len(), 3);
    assert_eq!(protein_for_biomass(3), 2);
    assert_eq!(churn("base:milk"), Some("base:cream"));
    assert_eq!(icebox_use(5, 2), Some(3));
    assert_eq!(
        strain_output("base:strain_lactic", "base:milk"),
        Some(("base:cheese", None))
    );
}

#[test]
fn victory_milestone_latch_fires_once_and_persists_across_reload() {
    let mut input = AgriVictoryInput {
        best_trait_sum: HYBRID_TRAIT_SUM_MIN,
        greenhouse_tier: 3,
        active_greenhouse_slots: 1,
        greenhouse_has_supply: true,
        functional_bee_count: MIN_FUNCTIONAL_BEES,
        bank_key_loci_covered: 6,
        bank_key_loci_total: 6,
        distinct_dishes_cooked: MIN_FEAST_DISHES,
        distinct_later_dishes_cooked: 0,
    };
    let partial = evaluate_agri_victory(&input);
    assert_eq!(partial.completed_count(), 4);
    assert!(!partial.all_met());

    input.distinct_later_dishes_cooked = 1;
    let full = evaluate_agri_victory(&input);
    assert!(full.all_met());

    let mut farm = FarmModule::system(7).unwrap();
    farm.command(120_000, b"supply 10 1000").unwrap();
    assert!(!farm.victory_state().settled);
    let settled = farm.record_victory(&input).expect("首次达成应触发通关结算");
    assert_eq!(settled.settled_at_ms, 120_000);
    assert_eq!(settled.completed_count, 5);
    // 即使输入回落，也不重复触发、不撤销通关状态。
    let dropped = AgriVictoryInput::default();
    assert!(farm.record_victory(&dropped).is_none());
    assert!(farm.victory_state().settled);
    assert_eq!(farm.victory_state().settled_at_ms, Some(120_000));

    let bytes = farm.save();
    let restored = farm.restore(farm.version(), &bytes).unwrap();
    assert!(restored.victory_state().settled);
    assert_eq!(restored.victory_state().settled_at_ms, Some(120_000));
    assert_eq!(restored.victory_state().latched, [true; 5]);

    // 经 World save/load 验证。
    let mut w = ModuleSet::new()
        .add(FarmModule)
        .build(WorldConfig {
            seed: 7,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    w.submit(RawCmd {
        target: FARM_ID.into(),
        player: 1,
        op: 1,
        expected_revision: 0,
        payload: b"supply 4 1000".to_vec(),
    })
    .unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut w2 = ModuleSet::new()
        .add(FarmModule)
        .build(WorldConfig {
            seed: 7,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    w2.load(&mut store).unwrap();
    assert_eq!(w2.digest(), w.digest());

    // 非法通关状态二进制必须拒绝。
    let bad = AgriVictoryState::decode(&[1, 1, 0, 0]);
    assert!(bad.is_err());
}
