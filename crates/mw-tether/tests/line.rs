use mw_tether::*;

fn cable(anchor: Anchor, strands: u8) -> Cable {
    let mut c = Cable::new(anchor, 30_000);
    let s = Segment {
        strands,
        quality: 950,
    };
    for _ in 0..anchor.segments() {
        c.lower(s).unwrap();
    }
    c
}

#[test]
fn weak_segments_fail_proof_and_the_weakest_sets_capacity() {
    let mut c = Cable::new(Anchor::Mountain, 30_000);
    let thin = Segment {
        strands: 1,
        quality: 1_000,
    };
    assert_eq!(c.lower(thin), Err(CableError::FailedProof));
    assert_eq!(c.capacity_kg(), 0);
    let mut c = cable(Anchor::Mountain, 2);
    assert_eq!(c.capacity_kg(), 38_000);
    assert_eq!(c.lower(thin), Err(CableError::AlreadyAnchored));
    c.thicken(0).unwrap();
    assert_eq!(c.capacity_kg(), 38_000, "一段加股不够");
    for i in 1..Anchor::Mountain.segments() {
        c.thicken(i).unwrap();
    }
    assert_eq!(c.capacity_kg(), 57_000);
}

#[test]
fn thin_cable_carries_one_freight_at_a_time() {
    let mut line = Line::new(cable(Anchor::Sea, 2), Supply::Laser);
    let up = |l: &mut Line, t| l.dispatch(t, Climber::Freight, Direction::Up, 20_000);
    up(&mut line, 0).unwrap();
    assert_eq!(up(&mut line, 600_000), Err(Refusal::Overload));
    line.dispatch(600_000, Climber::Fast, Direction::Up, 3_000)
        .unwrap_err();
    assert_eq!(line.settle(2_399_999), []);
    assert_eq!(line.settle(2_400_000).len(), 1);
    up(&mut line, 2_400_000).unwrap();
}

#[test]
fn opposite_climbers_need_a_station_where_they_meet() {
    let mut line = Line::new(cable(Anchor::Sea, 4), Supply::Core);
    line.dispatch(0, Climber::Freight, Direction::Up, 10_000)
        .unwrap();
    let down = |l: &mut Line| l.dispatch(0, Climber::Freight, Direction::Down, 10_000);
    assert_eq!(down(&mut line), Err(Refusal::Passing));
    assert!(line.add_station(20));
    down(&mut line).unwrap();
    assert!(!line.add_station(40), "超出缆长");
}

#[test]
fn settling_in_small_or_large_steps_gives_the_same_arrivals() {
    let build = || {
        let mut line = Line::new(cable(Anchor::Plain, 4), Supply::Core);
        for s in 0..38 {
            line.add_station(s);
        }
        line.dispatch(0, Climber::Freight, Direction::Down, 20_000)
            .unwrap();
        line.dispatch(10_000, Climber::Fast, Direction::Up, 1_000)
            .unwrap();
        line
    };
    let mut fine = build();
    let mut seen = Vec::new();
    for t in (0..=3_000_000).step_by(50) {
        seen.extend(fine.settle(t));
    }
    assert_eq!(seen, build().settle(3_000_000));
    assert_eq!(seen[0].trip.climber, Climber::Fast);
    assert!(seen[1].returned > 0 && seen[1].drawn == 0);
}

#[test]
fn core_takes_payload_and_laser_takes_power() {
    let laser = Line::new(cable(Anchor::Sea, 2), Supply::Laser);
    let core = Line::new(cable(Anchor::Sea, 2), Supply::Core);
    assert_eq!(laser.payload_limit_kg() - core.payload_limit_kg(), CORE_KG);
    let trip = Trip {
        climber: Climber::Freight,
        direction: Direction::Up,
        cargo_kg: 12_000,
        departed_ms: 0,
    };
    assert!(laser.energy(&trip).0 > core.energy(&trip).0);
    // 山顶缆短，同一趟更省。
    let short = Line::new(cable(Anchor::Mountain, 2), Supply::Core);
    assert!(short.energy(&trip).0 < core.energy(&trip).0);
}
