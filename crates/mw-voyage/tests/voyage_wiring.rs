//! Cross-module wiring tests for `mw-voyage`.

use std::collections::BTreeSet;

use mw_coord::{from_i64, Coord};
use mw_gates::access::flight_fuel;
use mw_life_support::{Outpost, CAPACITY};
use mw_voyage::capsule::{self, fuel_value_units, pay, total_fuel_units, FuelTier, Ship, SHIPS};
use mw_voyage::freight::*;
use mw_voyage::link::*;
use mw_voyage::outpost::{
    crop, drift, fresh, harvest, resupply, room, Tally, CONSOLE as OUTPOST_CONSOLE, DEVICES, SOLAR,
    WATER_PER_ICE,
};
use mw_voyage::protect::*;
use mw_voyage::reef::{is_cluster, Charge};
use mw_voyage::station::Station;
use mw_voyage::structures::{drill_layout, port_layout};
use mw_world::{BlockAccess, BlockId, BlockPos};
use mw_worldgen::world_region_environments::{Place, QUOTA_CAP};

#[test]
fn ship_table_and_fuel_rules_agree() {
    for ship in SHIPS {
        let found = (
            Ship::of_console(ship.console).map(|s| s.region),
            Ship::of_preset(ship.preset).map(|s| s.region),
            Ship::of_dimension(ship.dimension).map(|s| s.region),
        );
        assert_eq!(
            found,
            (Some(ship.region), Some(ship.region), Some(ship.region))
        );
        let need = ship.fuel();
        assert_eq!(need, flight_fuel(ship.segments, 0) * 2);
        let bill = pay(need, [2, 2, 4, 20, 40]).expect("mixed stock covers trip");
        let paid: u64 = capsule::FUELS
            .iter()
            .zip(bill)
            .map(|(k, n)| fuel_value_units(k).unwrap() * u64::from(n))
            .sum();
        assert!(paid >= need);
        assert!(total_fuel_units(&[("ion_cell_xenon", 2)]) >= need);
    }
    let tiers = (
        FuelTier::of_item("base:coal"),
        FuelTier::of_item("fuel_cell"),
        FuelTier::of_item("star_core_fuel"),
    );
    assert_eq!(
        tiers,
        (
            Some(FuelTier::Standard),
            Some(FuelTier::HighEnergy),
            Some(FuelTier::StarCore)
        )
    );
    assert!(Ship::of_console("base:unknown").is_none());
    assert!(Ship::of_preset("unknown").is_none());
    assert!(Ship::of_dimension("base:unknown").is_none());
}

#[test]
fn structures_and_capsule_layouts_are_disjoint() {
    let cap = capsule::layout();
    assert!(capsule::missing(cap.clone(), |_, _| true).is_empty());
    assert_eq!(
        capsule::missing(cap.clone(), |_, n| n != capsule::NOSE),
        [(capsule::NOSE, 1)]
    );
    for parts in [cap, drill_layout(), port_layout()] {
        let cells: BTreeSet<_> = parts.iter().map(|p| p.0).collect();
        assert_eq!(cells.len(), parts.len());
        assert!(!cells.contains(&[0, 0, 0]));
    }
}

#[test]
fn freight_determinism_liner_propellant_and_manifest() {
    let (mut single, mut stepped) = (Freight::default(), Freight::default());
    single.set_drills(0, 2);
    stepped.set_drills(0, 2);
    let total_ms = 5 * PERIOD_MS + 123_456;
    single.advance(total_ms, 2, |_| true);
    let mut t = 0;
    for dt in [17_000, 95_000, 211_000, 333_000, 500_000] {
        while t + dt <= total_ms {
            t += dt;
            stepped.advance(t, 2, |_| true);
        }
    }
    stepped.advance(total_ms, 2, |_| true);
    assert_eq!(single, stepped);

    let mut f = Freight::default();
    f.set_drills(0, 5);
    let (mut liner_used, mut prop_used) = (false, false);
    f.load(PERIOD_MS, 2, |ask| match ask {
        Ask::Fuel(_) => true,
        Ask::Liner => {
            liner_used = true;
            true
        }
        Ask::Propellant => {
            prop_used = true;
            true
        }
    });
    assert!(liner_used && prop_used);
    assert_eq!(f.pods.len(), 1);
    let pod = f.pods[0];
    assert_eq!(
        (pod.cargo, pod.arrive_ms),
        (LINED_CAPACITY, PERIOD_MS + SEGMENT_MS)
    );
    assert_eq!(
        f.hold + f.in_transit(),
        u32::try_from((PERIOD_MS * 5) / ORE_MS).unwrap()
    );

    let mut m = CargoManifest::from_scalar("ore_tungsten", pod.cargo, LINED_CAPACITY).unwrap();
    assert_eq!(pod.reconcile_manifest(&m), Ok(()));
    assert_eq!(m.unload("ore_tungsten", 100), Ok(100));
    assert!(matches!(
        pod.reconcile_manifest(&m),
        Err(ManifestError::TotalMismatch {
            expected: LINED_CAPACITY,
            actual: 500
        })
    ));
}

#[test]
fn freight_boundaries_and_fifo_delivery() {
    let mut f = Freight::default();
    f.set_drills(0, 100);
    f.advance(PERIOD_MS * 12, 2, |_| true);
    assert_eq!((f.pods.len(), f.hold), (MAX_PODS, HOLD_CAPACITY));
    assert!(f.pods.iter().all(|p| p.cargo == POD_CAPACITY));

    let first_arrive = f.pods[0].arrive_ms;
    assert_eq!(f.deliver(first_arrive - 1, |_| true), 0);
    assert_eq!(f.deliver(PERIOD_MS * 20, |_| false), 0);
    assert_eq!(f.pods.len(), MAX_PODS);

    let mut take_one = true;
    let delivered = f.deliver(PERIOD_MS * 20, |_| std::mem::replace(&mut take_one, false));
    assert_eq!((delivered, f.pods.len()), (POD_CAPACITY, MAX_PODS - 1));
}

#[test]
fn station_persists_64bit_coords_and_rejects_corrupt_bytes() {
    let far_x: Coord = from_i64(99_900_000_000).unwrap();
    let far_z: Coord = from_i64(-88_800_000_000).unwrap();
    let mut st = Station {
        site: Some([far_x, 64, far_z]),
        beacon_due: true,
        port: Some([far_z, 128, far_x]),
        ..Station::default()
    };
    st.freight.set_drills(1_000, 3);
    st.freight.advance(PERIOD_MS + 1_000, 1, |_| true);
    assert_eq!(st.freight.pods.len(), 1);

    let bytes = st.encode();
    assert_eq!(Station::decode(&bytes), Ok(st));
    assert!(Station::decode(&[1, 0]).is_err());
    assert!(Station::decode(&[2, 8]).is_err());
    assert!(Station::decode(&bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes;
    extra.push(0);
    assert!(Station::decode(&extra).is_err());
}

#[test]
fn manifest_atomic_transfer_rolls_back_on_overflow() {
    let (mut src, mut dst) = (CargoManifest::new(), CargoManifest::new());
    src.load("ore_titanium", 300, POD_CAPACITY).unwrap();
    dst.load("ore_tungsten", 350, POD_CAPACITY).unwrap();
    assert!(matches!(
        src.transfer_to(&mut dst, "ore_titanium", 100, POD_CAPACITY),
        Err(ManifestError::CapacityExceeded { .. })
    ));
    assert_eq!(
        (src.get("ore_titanium"), dst.get("ore_tungsten")),
        (300, 350)
    );
    assert_eq!(
        src.transfer_to(&mut dst, "ore_titanium", 50, POD_CAPACITY),
        Ok(50)
    );
    assert_eq!(src.total() + dst.total(), 650);
    assert!(matches!(
        src.load("   ", 1, POD_CAPACITY),
        Err(ManifestError::InvalidItem { .. })
    ));
}

#[test]
fn protect_gauge_coordinates_with_all_ships_and_recharge() {
    let full = [CORE, INSULATION, SEAL, SHIELDS[0], SHIELDS[2]];
    assert_eq!(suit_from(|k| full.contains(&k)).shield, 3);
    assert_eq!(suit_from(|k| k != CORE && full.contains(&k)).shield, 0);

    let bare = suit_from(|_| false);
    for ship in SHIPS {
        let mut g = Gauge::default();
        let recalled = (1..2000)
            .find(|_| g.step(&ship.env, &bare, Place::Outdoors, 1_000) == Event::Recall)
            .unwrap();
        assert_eq!(recalled, stay_secs(&ship.env, &bare, QUOTA_CAP));
    }

    let env = SHIPS[0].env;
    let mut g = Gauge::default();
    let said: Vec<Event> = (0..180)
        .map(|_| g.step(&env, &bare, Place::Outdoors, 1_000))
        .filter(|&e| e != Event::Quiet)
        .collect();
    assert_eq!(said, [Event::Below(75), Event::Below(50), Event::Below(25)]);
    assert!(g.wants_recharge());
    let before = g.units();
    g.recharge(&env, &bare);
    assert_eq!(g.units(), before + RECHARGE_UNITS);
    assert!(!g.wants_recharge());
    g.step(&env, &bare, Place::Shelter, 60_000);
    assert_eq!(g.units(), QUOTA_CAP);
}

struct SealedBox(bool);

impl BlockAccess for SealedBox {
    fn block(&self, p: BlockPos) -> Option<BlockId> {
        let inside = (-1..=1).contains(&p.x) && (-1..=1).contains(&p.z) && (1..=2).contains(&p.y);
        let open = inside || (self.0 && p.x > 1 && p.y == 1 && p.z == 0);
        Some(match (p.x, p.y, p.z) {
            (0, 0, 0) => BlockId(2),
            (1, 1, 0) if !self.0 => BlockId(3),
            _ if open => mw_world::AIR,
            _ => BlockId(1),
        })
    }
}

#[test]
fn outpost_link_uses_64bit_coords_and_room_checks_sealing() {
    let base: Coord = from_i64(500_000_000_000).unwrap();
    let mut rich = Outpost {
        water: CAPACITY,
        oxygen: CAPACITY,
        ..Outpost::default()
    };
    let (mut needy, mut far) = (Outpost::default(), Outpost::default());
    share(&mut [
        ([base, 0, base], &mut rich),
        ([base + LINK_RANGE, 0, base], &mut needy),
        ([base + LINK_RANGE + 1, 0, base], &mut far),
    ]);
    assert_eq!((needy.water, needy.oxygen), (ARRIVE, ARRIVE));
    assert_eq!((rich.water, far.water), (CAPACITY - SEND, 0));
    const { assert!(SPARE_ABOVE > NEEDY_BELOW) };

    let names = |id: BlockId| match id.0 {
        2 => OUTPOST_CONSOLE,
        3 => "base:airlock_door",
        _ => "base:stone",
    };
    assert!(room(&SealedBox(false), names, [0, 0, 0]).is_some());
    assert!(room(&SealedBox(true), names, [0, 0, 0]).is_none());

    let mut tally = Tally::default();
    tally.add(SOLAR, "base:stone");
    for (block, _) in DEVICES {
        tally.add(block, "base:regolith_t1");
    }
    assert_eq!(tally.step("base:far", 1).drift, drift("base:far"));
    assert_eq!(crop("base:far"), crop("base:reef"));

    let (mut wet, mut dry) = (fresh(), fresh());
    (dry.water, wet.water) = (0, CAPACITY - WATER_PER_ICE);
    assert_eq!(resupply(&mut [&mut wet, &mut dry], 2), 2);
    assert_eq!(dry.water, 2 * WATER_PER_ICE);
    (dry.carbon, dry.food) = (65, 130);
    assert_eq!(harvest(&mut dry), (2, 2));
    assert_eq!((dry.carbon, dry.food), (1, 2));
}

#[test]
fn reef_cluster_charge_and_identifiers() {
    let ids = [
        "base:energy_cluster_crystal",
        "base:energy_cluster_slag",
        "base:energy_cluster_tundra",
    ];
    assert!(ids.into_iter().all(is_cluster) && !is_cluster("energy_cluster_crystal"));
    let mut charge = Charge::full(1_000);
    assert_eq!(charge.draw(1_000), Ok(()));
    assert_eq!(charge.draw(1_900), Err(500));
    assert_eq!(charge.draw(501_000), Ok(()));
}
