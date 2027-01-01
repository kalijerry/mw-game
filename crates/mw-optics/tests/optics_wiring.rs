//! Cross-module wiring tests for `mw-optics` (`route`, `trace`, and `lib` contracts).

use mw_coord::Coord;
use mw_optics::{
    route_profile, Band, Cell, Element, Heading, Job, Layout, Reading, Verdict, MAX_OPTICS,
    MIN_QUALITY, MISMATCH, RANGE, SHAKE, SHAKE_REACH,
};

const OPEN: fn(Cell) -> bool = |_| false;

fn cell(x: Coord, y: Coord, z: Coord) -> Cell {
    [x, y, z]
}

fn layout(elements: &[(Cell, Element)]) -> Layout {
    Layout {
        elements: elements.iter().copied().collect(),
        ..Layout::default()
    }
}

fn lit(band: Band, strength: u32, quality: u32) -> Verdict {
    Verdict::Lit(Reading {
        band,
        strength,
        quality,
    })
}

#[test]
fn route_profile_matches_beam_range_and_band_power_rules() {
    let profile = route_profile();
    assert_eq!(profile.beam_range, RANGE);
    assert_eq!(profile.max_optics, MAX_OPTICS);
    assert_eq!(profile.vibration_reach, SHAKE_REACH);
    assert_eq!(profile.vibration_penalty, SHAKE);
    assert_eq!(profile.band_mismatch_penalty, MISMATCH);
    assert_eq!(profile.min_quality, MIN_QUALITY);
    assert_eq!(profile.gas_power_pct, Band::Gas.power_pct());
    assert_eq!(profile.crystal_power_pct, Band::Crystal.power_pct());
    assert_eq!(profile.diode_power_pct, Band::Diode.power_pct());

    let reach = Coord::from(profile.beam_range);
    let within = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East)),
        (cell(reach, 0, 0), Element::Station(Job::Cut)),
    ]);
    let solved_in = within.solve(&OPEN);
    assert_eq!(
        solved_in.stations[&cell(reach, 0, 0)],
        lit(Band::Gas, Band::Gas.strength(), 100)
    );
    assert_eq!(solved_in.path.len(), profile.beam_range as usize);
    assert!(solved_in.path.contains(&cell(reach, 0, 0)));

    let beyond = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East)),
        (cell(reach + 1, 0, 0), Element::Station(Job::Cut)),
    ]);
    let solved_out = beyond.solve(&OPEN);
    assert_eq!(solved_out.stations[&cell(reach + 1, 0, 0)], Verdict::Dark);
    assert_eq!(solved_out.path.len(), profile.beam_range as usize);
    assert!(!solved_out.path.contains(&cell(reach + 1, 0, 0)));
}

#[test]
fn heading_from_turn_wraps_and_traces_all_cardinal_directions() {
    let expected = [
        (0, Heading::North, cell(0, 2, -3)),
        (1, Heading::East, cell(3, 2, 0)),
        (2, Heading::South, cell(0, 2, 3)),
        (3, Heading::West, cell(-3, 2, 0)),
    ];
    for (turn, heading, target) in expected {
        assert_eq!(Heading::from_turn(turn), heading);
        assert_eq!(Heading::from_turn(turn + 4), heading);

        let l = layout(&[
            (cell(0, 2, 0), Element::Laser(Band::Diode, heading)),
            (target, Element::Station(Job::Inspect)),
        ]);
        let sol = l.solve(&OPEN);
        assert_eq!(sol.stations[&target], lit(Band::Diode, 500, 100));
        assert_eq!(sol.path.len(), 3);
        assert!(sol.path.contains(&target));
    }
}

#[test]
fn large_and_wrapping_64_bit_coordinates_trace_and_isolate() {
    let base_x: Coord = 1_i64 << 40;
    let base_z: Coord = -(1_i64 << 42);
    let laser_at = cell(base_x, 12, base_z);
    let station_at = cell(base_x + 6, 12, base_z);
    let mut far = layout(&[
        (laser_at, Element::Laser(Band::Crystal, Heading::East)),
        (station_at, Element::Station(Job::Weld)),
    ]);
    far.shakers.insert(cell(base_x + 6, 13, base_z + 4));
    assert!(far.shaken(station_at));
    assert_eq!(
        far.solve(&OPEN).stations[&station_at],
        lit(Band::Crystal, 800, 85)
    );

    // Pad at y = Coord::MAX wraps to isolate a station at y = Coord::MIN.
    let wrap_laser = cell(Coord::MAX - 1, Coord::MIN, Coord::MAX);
    let wrap_station = cell(Coord::MIN + 1, Coord::MIN, Coord::MAX);
    let mut wrap = layout(&[
        (wrap_laser, Element::Laser(Band::Gas, Heading::East)),
        (wrap_station, Element::Station(Job::Cut)),
    ]);
    wrap.shakers
        .insert(cell(Coord::MIN + 1, Coord::MIN, Coord::MAX - 2));
    assert!(wrap.shaken(wrap_station));
    wrap.pads
        .insert(cell(Coord::MIN + 1, Coord::MAX, Coord::MAX));
    assert!(!wrap.shaken(wrap_station));
    assert_eq!(
        wrap.solve(&OPEN).stations[&wrap_station],
        lit(Band::Gas, 1200, 100)
    );
}

#[test]
fn max_optics_cap_allows_eight_mirrors_and_blocks_ninth() {
    let build = |mirrors: usize| {
        let mut elements = vec![(cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East))];
        for i in 1..=mirrors {
            let x = i as Coord;
            elements.push((cell(x, 0, 0), Element::Mirror(Band::Gas, Heading::East)));
        }
        let target = cell(mirrors as Coord + 1, 0, 0);
        elements.push((target, Element::Station(Job::Inspect)));
        (layout(&elements), target)
    };

    let (eight, target_eight) = build(MAX_OPTICS);
    let mut expected_strength = Band::Gas.strength();
    for _ in 0..MAX_OPTICS {
        expected_strength = expected_strength * 9 / 10;
    }
    assert_eq!(
        eight.solve(&OPEN).stations[&target_eight],
        lit(Band::Gas, expected_strength, 100)
    );

    let (nine, target_nine) = build(MAX_OPTICS + 1);
    assert_eq!(nine.solve(&OPEN).stations[&target_nine], Verdict::Dark);
}

#[test]
fn splitters_attenuate_conserve_strength_and_reject_wrong_band() {
    let l = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East)),
        (cell(2, 0, 0), Element::Splitter(Band::Gas, Heading::South)),
        (cell(4, 0, 0), Element::Splitter(Band::Gas, Heading::South)),
        (cell(6, 0, 0), Element::Station(Job::Inspect)),
        (cell(4, 0, 2), Element::Station(Job::Inspect)),
        (cell(2, 0, 2), Element::Station(Job::Inspect)),
    ]);
    let stations = l.solve(&OPEN).stations;
    let first_branch = match stations[&cell(2, 0, 2)] {
        Verdict::Lit(r) => r.strength,
        other => panic!("expected lit first branch, got {other:?}"),
    };
    let second_straight = match stations[&cell(6, 0, 0)] {
        Verdict::Lit(r) => r.strength,
        other => panic!("expected lit straight branch, got {other:?}"),
    };
    let second_turn = match stations[&cell(4, 0, 2)] {
        Verdict::Lit(r) => r.strength,
        other => panic!("expected lit turned branch, got {other:?}"),
    };
    assert_eq!(first_branch, 540);
    assert_eq!(second_straight, 243);
    assert_eq!(second_turn, 243);
    assert!(first_branch + second_straight + second_turn < Band::Gas.strength());

    let blocked = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East)),
        (
            cell(2, 0, 0),
            Element::Splitter(Band::Crystal, Heading::South),
        ),
        (cell(4, 0, 0), Element::Station(Job::Inspect)),
        (cell(2, 0, 2), Element::Station(Job::Inspect)),
    ]);
    let blocked_sol = blocked.solve(&OPEN);
    assert_eq!(blocked_sol.stations[&cell(4, 0, 0)], Verdict::Dark);
    assert_eq!(blocked_sol.stations[&cell(2, 0, 2)], Verdict::Dark);
    assert!(blocked_sol.path.contains(&cell(2, 0, 0)));
    assert!(!blocked_sol.path.contains(&cell(3, 0, 0)));
}

#[test]
fn laser_stops_at_another_laser_and_records_blocking_cell() {
    let l = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Gas, Heading::East)),
        (cell(3, 0, 0), Element::Laser(Band::Diode, Heading::South)),
        (cell(6, 0, 0), Element::Station(Job::Cut)),
        (cell(3, 0, 3), Element::Station(Job::Mark)),
    ]);
    let sol = l.solve(&OPEN);
    assert_eq!(sol.stations[&cell(6, 0, 0)], Verdict::Dark);
    assert_eq!(sol.stations[&cell(3, 0, 3)], lit(Band::Diode, 500, 100));
    assert!(sol.path.contains(&cell(3, 0, 0)));
    assert!(!sol.path.contains(&cell(4, 0, 0)));
}

#[test]
fn vibration_height_and_scattered_quality_thresholds() {
    let mut l = layout(&[
        (cell(0, 0, 0), Element::Laser(Band::Crystal, Heading::East)),
        (cell(5, 0, 0), Element::Station(Job::Cut)),
    ]);
    // Vertical distance 2 does not shake.
    l.shakers.insert(cell(5, 2, 0));
    assert!(!l.shaken(cell(5, 0, 0)));
    assert_eq!(
        l.solve(&OPEN).stations[&cell(5, 0, 0)],
        lit(Band::Crystal, 800, 70)
    );

    // Mismatch (30) + 1 shaken part (15) => quality 55 == MIN_QUALITY (Lit).
    l.shakers = [cell(5, 1, 0)].into();
    assert_eq!(
        l.solve(&OPEN).stations[&cell(5, 0, 0)],
        lit(Band::Crystal, 800, MIN_QUALITY)
    );

    // Mismatch (30) + 2 shaken parts (30) => quality 40 < MIN_QUALITY (Scattered).
    l.shakers.insert(cell(0, 0, SHAKE_REACH as Coord));
    assert_eq!(l.solve(&OPEN).stations[&cell(5, 0, 0)], Verdict::Scattered);

    // Isolating only the laser restores quality back to MIN_QUALITY.
    l.pads.insert(cell(0, -1, 0));
    assert_eq!(
        l.solve(&OPEN).stations[&cell(5, 0, 0)],
        lit(Band::Crystal, 800, MIN_QUALITY)
    );
}

#[test]
fn multiple_lasers_pick_highest_ranked_verdict_deterministically() {
    let station = cell(5, 0, 5);
    let forward = [
        (station, Element::Station(Job::Cut)),
        // Weak ray (Diode strength 500 < Cut needs 520).
        (cell(5, 0, 1), Element::Laser(Band::Diode, Heading::South)),
        // Scattered ray (mismatch 30 + shaken laser 15 + shaken station 15 = 60).
        (cell(1, 0, 5), Element::Laser(Band::Crystal, Heading::East)),
        // Best ray (Gas matched, through one mirror => 1080 strength, shaken station only => 85).
        (cell(5, 0, 11), Element::Mirror(Band::Gas, Heading::North)),
        (cell(9, 0, 11), Element::Laser(Band::Gas, Heading::West)),
    ];
    let mut rev = forward;
    rev.reverse();

    let mut l1 = layout(&forward);
    l1.shakers.insert(cell(1, 0, 6));
    l1.shakers.insert(cell(5, 0, 6));
    let mut l2 = layout(&rev);
    l2.shakers.insert(cell(5, 0, 6));
    l2.shakers.insert(cell(1, 0, 6));

    let sol1 = l1.solve(&OPEN);
    let sol2 = l2.solve(&OPEN);
    assert_eq!(sol1, sol2);
    assert_eq!(sol1.stations[&station], lit(Band::Gas, 1080, 85));

    // When two matched beams hit the same station, higher strength wins on equal quality.
    let tie = layout(&[
        (cell(5, 0, 5), Element::Station(Job::Inspect)),
        (cell(0, 0, 5), Element::Laser(Band::Diode, Heading::East)),
        (cell(5, 0, 0), Element::Laser(Band::Gas, Heading::South)),
    ]);
    assert_eq!(
        tie.solve(&OPEN).stations[&cell(5, 0, 5)],
        lit(Band::Gas, 1200, 100)
    );
}
