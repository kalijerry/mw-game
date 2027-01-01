//! Cross-module wiring integration tests for `mw-tether`.

use mw_tether::{
    Anchor, Cable, CableError, Climber, Direction, Line, Refusal, Segment, Supply, Trip, CORE_KG,
    PROOF_PERMILLE, STRAND_KG,
};

fn seg(strands: u8, quality: u16) -> Segment {
    Segment { strands, quality }
}

fn trip(climber: Climber, direction: Direction, cargo_kg: u32, departed_ms: u64) -> Trip {
    Trip {
        climber,
        direction,
        cargo_kg,
        departed_ms,
    }
}

fn anchored_cable(anchor: Anchor, strands: u8, quality: u16, design_kg: u32) -> Cable {
    let mut cable = Cable::new(anchor, design_kg);
    for _ in 0..anchor.segments() {
        cable.lower(seg(strands, quality)).unwrap();
    }
    cable
}

#[test]
fn anchor_geometry_and_segment_proof_boundaries() {
    assert_eq!(Anchor::Sea.segments(), 40);
    assert_eq!(Anchor::Plain.segments(), 38);
    assert_eq!(Anchor::Mountain.segments(), 32);

    assert!(Anchor::Sea.yard_kg_per_hour() > Anchor::Plain.yard_kg_per_hour());
    assert!(Anchor::Plain.yard_kg_per_hour() > Anchor::Mountain.yard_kg_per_hour());

    let full = seg(2, 1_000);
    assert_eq!(full.strength_kg(), 2 * STRAND_KG);
    assert_eq!(seg(2, 1_500).strength_kg(), full.strength_kg());

    assert_eq!(PROOF_PERMILLE, 1_250);
    assert!(full.passes(32_000));
    assert!(!full.passes(32_001));

    let empty = seg(0, 1_000);
    assert_eq!(empty.strength_kg(), 0);
    assert!(empty.passes(0));
    assert!(!empty.passes(1));
}

#[test]
fn lowering_order_replace_and_out_of_range_errors() {
    let mut cable = Cable::new(Anchor::Mountain, 30_000);
    assert_eq!(cable.thicken(0), Err(CableError::NoSegment));

    let (strong, weak_ok, too_weak) = (seg(3, 1_000), seg(2, 1_000), seg(1, 1_000));
    for _ in 0..Anchor::Mountain.segments() - 1 {
        cable.lower(strong).unwrap();
    }
    assert!(!cable.anchored());
    assert_eq!(cable.lowered(), 31);
    // The last lowered segment sits at index 0 (ground anchor).
    cable.lower(weak_ok).unwrap();
    assert!(cable.anchored());
    assert_eq!(cable.capacity_kg(), 40_000);

    let top = Anchor::Mountain.segments();
    assert_eq!(cable.thicken(top), Err(CableError::NoSegment));
    assert_eq!(cable.thicken(u32::MAX), Err(CableError::NoSegment));
    assert_eq!(cable.replace(top, strong), Err(CableError::NoSegment));

    assert_eq!(cable.replace(0, too_weak), Err(CableError::FailedProof));
    assert_eq!(cable.capacity_kg(), 40_000);

    assert_eq!(cable.replace(0, strong), Ok(weak_ok));
    assert_eq!(cable.capacity_kg(), 60_000);
}

#[test]
fn unanchored_and_invalid_dispatch_refusals() {
    let mut unanchored = Line::new(Cable::new(Anchor::Plain, 30_000), Supply::Core);
    assert_eq!(unanchored.payload_limit_kg(), 0);
    assert_eq!(
        unanchored.dispatch(0, Climber::Fast, Direction::Up, 0),
        Err(Refusal::NotAnchored)
    );

    let mut line = Line::new(
        anchored_cable(Anchor::Plain, 3, 1_000, 30_000),
        Supply::Core,
    );
    assert_eq!(line.payload_limit_kg(), 60_000 - CORE_KG);
    assert_eq!(
        line.dispatch(0, Climber::Fast, Direction::Up, 3_001),
        Err(Refusal::Cargo)
    );
    assert_eq!(
        line.dispatch(0, Climber::Freight, Direction::Up, 20_001),
        Err(Refusal::Cargo)
    );

    assert!(line.add_station(0));
    assert!(!line.add_station(0));
    assert!(!line.add_station(Anchor::Plain.segments()));

    assert_eq!(
        line.dispatch(0, Climber::Freight, Direction::Up, 20_000),
        Ok(1)
    );
    assert_eq!(
        line.dispatch(29_999, Climber::Freight, Direction::Up, 18_000),
        Err(Refusal::Headway)
    );
    assert_eq!(
        line.dispatch(30_000, Climber::Freight, Direction::Up, 18_000),
        Ok(2)
    );
    assert_eq!(
        line.dispatch(60_000, Climber::Fast, Direction::Up, 0),
        Err(Refusal::Overload)
    );
    assert_eq!(line.running().count(), 2);
}

#[test]
fn same_direction_overtaking_requires_passing_station() {
    let freight = trip(Climber::Freight, Direction::Up, 0, 0);
    let fast = trip(Climber::Fast, Direction::Up, 0, 600_000);
    // Floor division makes both trips first share height 14_999 at t = 899_980 ms (segment 14).
    assert_eq!(freight.height_at(899_980, 38), Some(14_999));
    assert_eq!(fast.height_at(899_980, 38), Some(14_999));
    assert_eq!(freight.height_at(900_000, 38), Some(15_000));
    assert_eq!(fast.height_at(900_000, 38), Some(15_000));

    let mut line = Line::new(
        anchored_cable(Anchor::Plain, 4, 1_000, 30_000),
        Supply::Laser,
    );
    line.dispatch(0, Climber::Freight, Direction::Up, 0)
        .unwrap();
    assert_eq!(
        line.dispatch(600_000, Climber::Fast, Direction::Up, 0),
        Err(Refusal::Passing)
    );
    assert!(line.add_station(13));
    assert_eq!(
        line.dispatch(600_000, Climber::Fast, Direction::Up, 0),
        Err(Refusal::Passing)
    );
    assert!(line.add_station(14));
    assert_eq!(
        line.dispatch(600_000, Climber::Fast, Direction::Up, 0),
        Ok(2)
    );
}

#[test]
fn opposite_direction_dispatch_skips_headway_at_crossing_station() {
    let up = trip(Climber::Freight, Direction::Up, 0, 0);
    let down = trip(Climber::Fast, Direction::Down, 0, 0);
    assert_eq!(up.height_at(480_000, 32), Some(8_000));
    assert_eq!(down.height_at(480_000, 32), Some(8_000));

    let mut line = Line::new(
        anchored_cable(Anchor::Mountain, 4, 1_000, 30_000),
        Supply::Core,
    );
    assert_eq!(line.dispatch(0, Climber::Freight, Direction::Up, 0), Ok(1));
    assert_eq!(
        line.dispatch(0, Climber::Fast, Direction::Down, 0),
        Err(Refusal::Passing)
    );
    assert!(line.add_station(8));
    assert_eq!(line.dispatch(0, Climber::Fast, Direction::Down, 0), Ok(2));

    let first = line.settle(640_000);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, 2);
    assert_eq!(line.running().count(), 1);
    assert!(line.settle(640_000).is_empty());

    let second = line.settle(1_920_000);
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].id, 1);
    assert_eq!(line.running().count(), 0);
}

#[test]
fn trip_height_bounds_and_single_delivery_determinism() {
    let segments = Anchor::Mountain.segments();
    let up = trip(Climber::Fast, Direction::Up, 500, 10_000);
    let down = trip(Climber::Fast, Direction::Down, 500, 10_000);
    let arrive = 10_000 + u64::from(segments) * Climber::Fast.segment_ms();
    let top_h = u64::from(segments) * 1_000;

    assert_eq!(up.arrives_ms(segments), arrive);
    assert_eq!(up.height_at(9_999, segments), None);
    assert_eq!(up.height_at(10_000, segments), Some(0));
    assert_eq!(up.height_at(arrive, segments), Some(top_h));
    assert_eq!(up.height_at(arrive + 1, segments), None);

    assert_eq!(down.height_at(9_999, segments), None);
    assert_eq!(down.height_at(10_000, segments), Some(top_h));
    assert_eq!(down.height_at(arrive, segments), Some(0));
    assert_eq!(down.height_at(arrive + 1, segments), None);

    let run = || {
        let mut line = Line::new(
            anchored_cable(Anchor::Mountain, 4, 1_000, 30_000),
            Supply::Laser,
        );
        line.add_station(8);
        assert_eq!(
            line.dispatch(0, Climber::Freight, Direction::Up, 1_000),
            Ok(1)
        );
        assert_eq!(
            line.dispatch(0, Climber::Fast, Direction::Down, 2_000),
            Ok(2)
        );
        let mut out = line.settle(arrive);
        out.extend(line.settle(arrive));
        out.extend(line.settle(3_000_000));
        out
    };
    let (a, b) = (run(), run());
    assert_eq!(a, b);
    assert_eq!(a.len(), 2);
}

#[test]
fn supply_energy_exact_permille_and_tonne_rounding() {
    assert_eq!(Supply::Laser.permille(Direction::Up, 40), (1_800, 0));
    assert_eq!(Supply::Laser.permille(Direction::Down, 40), (0, 0));
    assert_eq!(Supply::Core.permille(Direction::Up, 40), (1_250, 0));
    assert_eq!(Supply::Core.permille(Direction::Down, 40), (0, 400));

    let cable = anchored_cable(Anchor::Mountain, 4, 1_000, 30_000);
    let core = Line::new(cable.clone(), Supply::Core);
    let laser = Line::new(cable, Supply::Laser);

    let up_empty = trip(Climber::Fast, Direction::Up, 0, 0);
    let up_one_kg = trip(Climber::Fast, Direction::Up, 1, 0);
    let down_empty = trip(Climber::Fast, Direction::Down, 0, 0);

    assert_eq!(core.energy(&up_empty), (16_000, 0));
    assert_eq!(core.energy(&up_one_kg), (20_000, 0));
    assert_eq!(core.energy(&down_empty), (0, 5_120));
    assert_eq!(laser.energy(&up_one_kg), (26_880, 0));
    assert_eq!(laser.energy(&down_empty), (0, 0));
}
