use super::*;
use mw_world::Coord;
use std::collections::BTreeSet;

#[test]
fn capsule_drill_and_cargo_layouts_have_unique_64bit_positions() {
    let origins = [
        BlockPos::new(0, 64, 0),
        BlockPos::new(5_000_000_000_i64 as Coord, -32, -8_000_000_000_i64 as Coord),
    ];
    for origin in origins {
        let cap = plan_capsule_layout(origin);
        assert_eq!(cap.len(), 9 + 1 + 8 + 2);
        let cap_cells: BTreeSet<_> = cap.iter().map(|p| p.pos).collect();
        assert_eq!(cap_cells.len(), cap.len());
        let summary = summarize_parts(&cap);
        assert!(summary.contains(&(VOYAGE_PAD, 9)));
        assert!(summary.contains(&(VOYAGE_TANK, 8)));
        assert!(summary.contains(&(VOYAGE_CONSOLE, 1)));
        assert!(summary.contains(&(VOYAGE_HULL, 1)));
        assert!(summary.contains(&(VOYAGE_NOSE, 1)));

        let drill = plan_drill_layout(origin);
        assert_eq!(drill.len(), 7);
        let drill_cells: BTreeSet<_> = drill.iter().map(|p| p.pos).collect();
        assert_eq!(drill_cells.len(), drill.len());
        assert!(!drill_cells.contains(&origin));

        let port = plan_cargo_port_layout(origin);
        assert_eq!(port.len(), 9 + 1 + 12 + 1);
        let port_cells: BTreeSet<_> = port.iter().map(|p| p.pos).collect();
        assert_eq!(port_cells.len(), port.len());
    }
}

#[test]
fn fuel_load_prefers_coke_and_rejects_shortfall() {
    let load = plan_fuel_load(FAR_ROUND_TRIP_FUEL, 100, 50).expect("enough coke");
    assert_eq!(load, FuelLoad { coke: 80, coal: 0 });
    assert_eq!(load.units(), FAR_ROUND_TRIP_FUEL);

    let mixed = plan_fuel_load(FAR_ROUND_TRIP_FUEL, 20, 150).expect("mixed");
    assert_eq!(
        mixed,
        FuelLoad {
            coke: 20,
            coal: 120
        }
    );
    assert_eq!(mixed.units(), FAR_ROUND_TRIP_FUEL);

    let round_up = plan_fuel_load(5, 3, 0).expect("extra coke covers odd unit");
    assert_eq!(round_up, FuelLoad { coke: 3, coal: 0 });
    assert!(round_up.units() >= 5);

    assert_eq!(plan_fuel_load(FAR_ROUND_TRIP_FUEL, 79, 1), None);
}

#[test]
fn five_tier_fuel_bill_matches_capsule_priority() {
    // 1 支氙离子罐覆盖 160 份往返燃料。
    let xenon = plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [1, 5, 5, 10, 10]).expect("xenon");
    assert_eq!(xenon.counts, [1, 0, 0, 0, 0]);
    assert_eq!(xenon.units(), 160);

    // 2 支氪离子罐覆盖 160 份。
    let krypton = plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 2, 4, 0, 0]).expect("krypton");
    assert_eq!(krypton.counts, [0, 2, 0, 0, 0]);

    // 混用：1 支氪（80）+ 1 支航段燃料（40）+ 20 焦炭（40）= 160。
    let mixed = plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 1, 1, 50, 0]).expect("mixed");
    assert_eq!(mixed.counts, [0, 1, 1, 20, 0]);
    assert_eq!(mixed.units(), 160);

    // 零头凑不齐时多烧一支最小整支。
    let extra = plan_voyage_fuel(140, [0, 0, 4, 0, 0]).expect("extra cell");
    assert_eq!(extra.counts, [0, 0, 4, 0, 0]);
    assert!(extra.units() >= 140);

    // 不足时返回 None。
    assert_eq!(
        plan_voyage_fuel(FAR_ROUND_TRIP_FUEL, [0, 0, 3, 19, 1]),
        None
    );
    assert_eq!(total_fuel_units([1, 1, 1, 5, 10]), 160 + 80 + 40 + 10 + 10);
}

#[test]
fn block_key_matching_ignores_base_prefix() {
    assert!(block_matches_key("base:voyage_beacon", VOYAGE_BEACON));
    assert!(block_matches_key("voyage_beacon", "base:voyage_beacon"));
    assert!(block_matches_key("base:ore_tungsten", FAR_ORE_TUNGSTEN));
    assert!(!block_matches_key("base:ore_iron", FAR_ORE_TUNGSTEN));
}

#[test]
fn far_return_checks_stock_and_reports_only_new_ore() {
    let check = far_mine::check_tungsten_cargo;
    assert_eq!(check(64, 64, 64), Ok(0));
    assert_eq!(check(48, 64, 65), Ok(16));
    assert!(check(48, 63, 65).is_err());
    assert!(check(48, 72, 70).is_err());
    assert!(check(70, 64, 64).is_err());
}

#[test]
fn same_dimension_recall_requires_correction_back_to_beacon() {
    let beacon = BlockPos::new(5_000_000_000, 70, -8_000_000_000);
    let mine = beacon.offset([48, -38, 14]);
    let landing = beacon.offset([-2, 0, 0]);
    let other = beacon.offset([0, 20, 0]);
    let corrected = far_mine::corrected_to_beacon;

    assert!(corrected(mine, landing, beacon, true));
    assert!(!corrected(mine, landing, beacon, false));
    assert!(!corrected(mine, other, beacon, true));
    assert!(!corrected(beacon, landing, beacon, true));
}

#[test]
fn voyage_state_machine_walks_round_trip_and_tracks_ores() {
    let console = BlockPos::new(1_000_000_000_000, 70, 2_000_000_000_000);
    let mut plan = VoyagePlan::new(console, 12, 4);
    assert_eq!(plan.phase, VoyagePhase::PrepareParts);
    assert_eq!(
        plan.missing_ores(),
        vec![(FAR_ORE_TUNGSTEN, 12), (FAR_ORE_URANIUM, 4)]
    );

    plan.mark_parts_ready();
    assert_eq!(plan.phase, VoyagePhase::BuildCapsule);
    plan.mark_capsule_built();
    assert_eq!(plan.phase, VoyagePhase::LoadFuel);

    assert!(!plan.load_fuel(80));
    assert_eq!(plan.phase, VoyagePhase::LoadFuel);
    assert!(plan.load_fuel(80));
    assert_eq!(plan.phase, VoyagePhase::LaunchToFar);

    plan.mark_arrived_far();
    assert_eq!(plan.phase, VoyagePhase::MineFarOres);
    assert!(!plan.record_ores(8, 2));
    assert_eq!(
        plan.missing_ores(),
        vec![(FAR_ORE_TUNGSTEN, 4), (FAR_ORE_URANIUM, 2)]
    );
    assert!(plan.record_ores(4, 2));
    assert!(plan.missing_ores().is_empty());
    assert_eq!(plan.phase, VoyagePhase::BuildCargoPort);

    plan.mark_cargo_port_built();
    assert_eq!(plan.phase, VoyagePhase::ReturnHome);
    plan.mark_returned_home();
    assert_eq!(plan.phase, VoyagePhase::Done);
}
