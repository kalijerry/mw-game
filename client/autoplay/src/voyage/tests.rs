use super::*;
use std::collections::BTreeSet;

#[test]
fn capsule_drill_and_cargo_layouts_have_unique_64bit_positions() {
    let origins = [
        BlockPos::new(0, 64, 0),
        BlockPos::new(5_000_000_000_i64, -32, -8_000_000_000_i64),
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
