//! 多方块平行扩容、流体直连与副产物闭环图谱集成测试。

use mw_machine::industry_materials_8::compute_overclock;
use mw_machine_ui::byproduct_atlas::{
    typical_byproduct_atlas, ByproductAtlas, ByproductEdge, LoopStatus, ResourceRef,
};
use mw_machine_ui::multiblock_expand::{advise_expansion, ExpansionBottleneck, ExpansionSpec};
use mw_machine_ui::overclock_hint::{
    compute_overclock_hint, compute_proportional_hint, OverclockMode, ThermalBudget,
};

#[test]
fn overclock_hint_strictly_matches_simulation_rules() {
    let budget = ThermalBudget {
        heat_capacity: 120,
        heat_per_step: 40,
        ambient_margin: 0,
    };
    for drive in 0..=7u8 {
        for device in 0..=5u8 {
            let plan = compute_overclock(drive, device);
            let hint = compute_overclock_hint(drive, device, 4_000, 180, Some(budget));
            assert_eq!(hint.plan, plan);
            assert_eq!(hint.extra_tiers, plan.extra_tiers);
            assert_eq!(hint.estimated_duration_ms, plan.scale_duration_ms(4_000));
            assert_eq!(hint.estimated_power, plan.scale_power(180));
            if plan.unlocked {
                assert_eq!(hint.mode, OverclockMode::Lossy);
                assert!(hint.energy_ratio_percent > 100);
                let prop = compute_proportional_hint(drive, device, 4_000, 180, Some(budget));
                assert_eq!(prop.mode, OverclockMode::Proportional);
                assert_eq!(prop.energy_ratio_percent, 100);
            } else {
                assert_eq!(hint.mode, OverclockMode::Standard);
                assert_eq!(hint.energy_ratio_percent, 100);
            }
        }
    }
}

#[test]
fn typical_byproducts_cover_at_least_five_paths_and_all_pipe_direct() {
    let atlas = typical_byproduct_atlas();
    assert!(atlas.all_direct_fluid(), "中期核心化工副产必须支持管线直连");

    let closed_loops = [
        ResourceRef::fluid("acid_mist"),
        ResourceRef::item("sulfur_dust"),
        ResourceRef::item("spent_catalyst"),
    ];
    for bp in &closed_loops {
        let path = atlas.lookup(bp);
        assert_eq!(path.status, LoopStatus::ClosedLoop, "{bp:?} 应形成闭环");
        assert!(path.has_cycle);
        assert!(!path.cycle_nodes.is_empty());
        assert!(path.pipe_direct_all);
        assert!(!path.recovery_steps.is_empty());
    }

    let refined = [
        ResourceRef::item("mineral_slag"),
        ResourceRef::fluid("brine_tail"),
        ResourceRef::item("smelt_ash"),
    ];
    for bp in &refined {
        let path = atlas.lookup(bp);
        assert_eq!(path.status, LoopStatus::Refined, "{bp:?} 应有精炼去向");
        assert!(path.pipe_direct_all);
        assert!(!path.recovery_steps.is_empty());
    }

    let blocking = atlas.blocking_byproducts();
    assert!(blocking.contains(&ResourceRef::item("inert_cinder")));
    let cinder_path = atlas.lookup(&ResourceRef::item("inert_cinder"));
    assert_eq!(cinder_path.status, LoopStatus::DeadEnd);
    assert!(cinder_path.blocks_line);

    let cycles = atlas.cycle_nodes();
    assert!(cycles.contains(&ResourceRef::fluid("acid_mist")));
    assert!(cycles.contains(&ResourceRef::item("sulfur_dust")));
    assert!(cycles.contains(&ResourceRef::item("spent_catalyst")));
}

#[test]
fn non_direct_fluid_recipe_is_flagged_by_atlas() {
    let atlas = ByproductAtlas::from_recipes([ByproductEdge {
        recipe_id: 90,
        label: "旧式倒罐反应".into(),
        inputs: vec![ResourceRef::fluid("raw_solvent")],
        outputs: vec![ResourceRef::fluid("clean_solvent")],
        byproducts: vec![],
        fluid_direct: false,
    }]);
    assert!(!atlas.all_direct_fluid());
    let path = atlas.lookup(&ResourceRef::fluid("raw_solvent"));
    assert!(!path.pipe_direct_all);
}

#[test]
fn expansion_advisor_calculates_input_and_energy_bottlenecks() {
    let energy_limited = ExpansionSpec {
        name: "多方块化工塔".into(),
        base_parallel: 4,
        current_input_hatches: 4,
        current_energy_hatches: 1,
        hatches_per_parallel: 1,
        power_per_parallel: 200,
        energy_hatch_capacity: 400,
        shared_wall_cells: 12,
        unit_shell_cells: 30,
        target_parallel: 4,
        supports_pipe_direct: true,
    };
    let advice = advise_expansion(&energy_limited);
    assert_eq!(advice.current_parallel, 2);
    assert_eq!(advice.add_input_hatches, 0);
    assert_eq!(advice.add_energy_hatches, 1);
    assert_eq!(advice.bottleneck, ExpansionBottleneck::EnergyHatch);
    assert_eq!(advice.saved_shell_cells, 24);
    assert_eq!(advice.net_new_shell_cells, 36);
    assert_eq!(advice.throughput_ratio_percent, 200);
}
