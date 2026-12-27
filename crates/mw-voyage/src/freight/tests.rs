use super::*;

#[test]
fn a_liner_carries_half_as_much_again_on_the_same_fuel() {
    let mut f = Freight::default();
    f.set_drills(0, 3);
    let mut asked = Vec::new();
    f.load(PERIOD_MS, 2, |ask| {
        asked.push(ask);
        true
    });
    assert_eq!(
        asked,
        [
            Ask::Fuel(flight_fuel(2, POD_CAPACITY)),
            Ask::Liner,
            Ask::Propellant
        ]
    );
    assert_eq!((f.pods[0].cargo, f.hold), (LINED_CAPACITY, 300));
}

#[test]
fn a_half_empty_pod_keeps_its_liner() {
    let mut f = Freight::default();
    f.set_drills(0, 1);
    f.load(PERIOD_MS, 2, |ask| {
        assert!(!matches!(ask, Ask::Liner));
        true
    });
    assert_eq!(f.pods[0].cargo, 300);
}

/// 设计样例：远外域一座钻机，第 600 秒发 300 份、燃料 140，第 720 秒到。
#[test]
fn matches_the_design_table() {
    let mut f = Freight::default();
    f.set_drills(0, 1);
    let mut burnt = Vec::new();
    f.advance(600_000, 2, |n| {
        burnt.push(n);
        true
    });
    assert_eq!(burnt, [140]);
    assert_eq!(
        f.pods,
        [Pod {
            arrive_ms: 720_000,
            cargo: 300
        }]
    );
    assert_eq!(f.deliver(719_999, |_| true), 0);
    assert_eq!(f.deliver(720_000, |_| true), 300);
    f.advance(1_500_000, 2, |_| true);
    assert_eq!(f.deliver(1_500_000, |_| true), 300);
    assert_eq!(f.hold, 150);
}

#[test]
fn step_size_does_not_change_the_result() {
    let run = |step: u64| {
        let mut f = Freight::default();
        f.set_drills(5, 3);
        let mut now = 5;
        while now < 9_000_005 {
            now = (now + step).min(9_000_005);
            f.advance(now, 2, |_| true);
            f.deliver(now, |c| c < 400);
        }
        f
    };
    assert_eq!(run(9_000_000), run(777));
}

#[test]
fn no_fuel_keeps_the_ore_and_a_full_receiver_stops_launches() {
    let mut f = Freight::default();
    f.set_drills(0, 4);
    f.advance(600_000, 2, |_| false);
    assert_eq!((f.hold, f.pods.len()), (1_200, 0));
    f.advance(PERIOD_MS * 20, 2, |_| true);
    assert_eq!(f.pods.len(), MAX_PODS);
    assert_eq!(f.hold, HOLD_CAPACITY);
}

#[test]
fn reconciles_manifest_with_legacy_scalars() {
    let mut f = Freight::default();
    f.set_drills(0, 1);
    f.advance(600_000, 2, |_| true);
    let pod = f.pods[0];
    let mut pod_manifest = CargoManifest::new();
    pod_manifest
        .load("ore_tungsten", 200, POD_CAPACITY)
        .unwrap();
    pod_manifest.load("ore_uranium", 100, POD_CAPACITY).unwrap();
    assert_eq!(pod.reconcile_manifest(&pod_manifest), Ok(()));

    pod_manifest.load("ore_titanium", 1, POD_CAPACITY).unwrap();
    assert_eq!(
        pod.reconcile_manifest(&pod_manifest),
        Err(ManifestError::TotalMismatch {
            expected: 300,
            actual: 301
        })
    );

    f.advance(700_000, 2, |_| true);
    assert_eq!(f.hold, 50);
    let hold_manifest = CargoManifest::from_scalar("ore_tungsten", f.hold, HOLD_CAPACITY).unwrap();
    assert_eq!(f.reconcile_hold(&hold_manifest), Ok(()));
}

#[test]
fn propellant_halves_the_flight_and_nothing_else() {
    let flight = |boost: bool| {
        let mut f = Freight::default();
        f.set_drills(0, 3);
        f.load(PERIOD_MS, 4, |ask| boost || ask != Ask::Propellant);
        (f.pods[0].arrive_ms - PERIOD_MS, f.pods[0].cargo)
    };
    let (slow, cargo) = flight(false);
    assert_eq!(flight(true), (slow / 2, cargo));
}
