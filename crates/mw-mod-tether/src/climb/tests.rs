use mw_tether::{Anchor, Cable, Line, Segment, Supply};

use super::*;

struct Yard {
    climbers: u32,
    stations: u32,
    pods: u32,
    delivered: u32,
    kind: Pod,
    full: bool,
    blocked: bool,
    unloaded: Vec<Down>,
}

fn pop(n: &mut u32) -> bool {
    let left = n.checked_sub(1);
    *n = left.unwrap_or(0);
    left.is_some()
}

impl AnchorIo for Yard {
    fn take_segment(&mut self, _: BlockPos) -> bool {
        false
    }
    fn take_climber(&mut self, _: BlockPos) -> bool {
        pop(&mut self.climbers)
    }
    fn has_climber(&mut self, _: BlockPos) -> bool {
        self.climbers > 0
    }
    fn take_station(&mut self, _: BlockPos) -> bool {
        pop(&mut self.stations)
    }
    fn has_station(&mut self, _: BlockPos) -> bool {
        self.stations > 0
    }
    fn take_core(&mut self, _: BlockPos) -> bool {
        false
    }
    fn has_core(&mut self, _: BlockPos) -> bool {
        false
    }
    fn take_pod(&mut self, _: BlockPos, wanted: &dyn Fn(Pod) -> bool) -> Option<Pod> {
        (wanted(self.kind) && pop(&mut self.pods)).then_some(self.kind)
    }
    fn deliver(&mut self, _: Pod) -> bool {
        self.delivered += 1;
        !self.full
    }
    fn unload(&mut self, _: BlockPos, _: Pod, back: Down) -> bool {
        if self.blocked {
            return false;
        }
        self.unloaded.push(back);
        true
    }
}

const AT: fn() -> BlockPos = || BlockPos::new(0, 0, 0);

fn anchored() -> State {
    let mut s = State::new(Anchor::Plain);
    (0..Anchor::Plain.segments()).for_each(|_| s.lower_one());
    s
}

fn yard(climbers: u32, stations: u32, pods: u32) -> Yard {
    Yard {
        climbers,
        stations,
        pods,
        delivered: 0,
        kind: Pod::Water,
        full: false,
        blocked: false,
        unloaded: Vec::new(),
    }
}

#[test]
fn each_pod_is_delivered_once_however_time_is_cut() {
    let top = one_way(Anchor::Plain.segments());
    for (climbers, stations) in [(1, 0), (2, 1), (3, 2)] {
        let mut seen = Vec::new();
        for step in [top * 12, 7_000] {
            let mut s = anchored();
            let mut yard = yard(climbers, stations, 20);
            for _ in 0..(top * 12).div_ceil(step) {
                s.run(AT(), step, &mut yard);
            }
            seen.push(yard.delivered);
        }
        assert_eq!(seen[0], seen[1]);
        assert!(seen[0] >= 6 * climbers - climbers, "{climbers}: {seen:?}");
    }
}

#[test]
fn a_second_climber_needs_a_passing_station() {
    let mut s = anchored();
    let mut yard = yard(2, 0, 4);
    s.run(AT(), 1_000, &mut yard);
    assert_eq!((s.climbers, yard.climbers), (1, 1));
    // 车在路上时送来会车站：先停发，车回来再装。
    yard.stations = 1;
    let top = one_way(Anchor::Plain.segments());
    s.run(AT(), top * 2, &mut yard);
    assert_eq!((s.stations, s.climbers), (1, 2));
}

#[test]
fn the_timetable_only_crosses_at_stations() {
    let anchor = Anchor::Plain;
    let segments = anchor.segments();
    let top = one_way(segments);
    for stations in [1, MAX_STATIONS] {
        let lanes = u32::from(stations) + 1;
        let mut cable = Cable::new(anchor, crate::DESIGN_KG);
        let strand = Segment {
            strands: 3,
            quality: 1_000,
        };
        (0..segments).for_each(|_| cable.lower(strand).unwrap());
        let mut line = Line::new(cable, Supply::Laser);
        (1..lanes).for_each(|k| assert!(line.add_station(segments * k / lanes)));
        let mut trips: Vec<(u64, Direction)> = (0..4)
            .flat_map(|round| (0..lanes).map(move |car| (round, car)))
            .flat_map(|(round, car)| {
                let start = top * 2 * round + top * 2 / u64::from(lanes) * u64::from(car);
                [(start, Direction::Up), (start + top, Direction::Down)]
            })
            .collect();
        trips.sort_by_key(|t| t.0);
        for (at, way) in trips {
            let kg = if way == Direction::Up { POD_KG } else { 0 };
            line.settle(at);
            assert!(line.dispatch(at, Climber::Freight, way, kg).is_ok(), "{at}");
        }
    }
}

#[test]
fn no_power_stops_the_way_up_but_not_the_way_down() {
    let top = one_way(Anchor::Plain.segments());
    let mut s = anchored();
    let mut yard = yard(1, 0, 1);
    s.run(AT(), 1_000, &mut yard);
    s.powered = false;
    s.run(AT(), top, &mut yard);
    assert_eq!(yard.delivered, 0);
    s.powered = true;
    s.run(AT(), top, &mut yard);
    s.powered = false;
    s.run(AT(), top, &mut yard);
    assert_eq!(yard.delivered, 1);
    assert!(s.cars.iter().all(Option::is_none));
}

#[test]
fn a_conductive_core_draws_less_and_gets_some_back_on_the_way_down() {
    let top = one_way(Anchor::Plain.segments());
    let mut s = anchored();
    let mut yard = yard(2, 1, 2);
    s.run(AT(), 1_000, &mut yard);
    let laser = s.demand();
    s.core = true;
    // 平原缆 38 段：激光上行是理想能耗的 1.77 倍，导电芯 1.25 倍，下行回送 0.4 倍。
    assert_eq!((laser, s.demand()), (200, 141));
    // 一车下行一车上行时，回送的电抵掉一部分。
    s.run(AT(), top, &mut yard);
    assert_eq!(s.demand(), 141 - 45);
}

#[test]
fn a_process_pod_brings_goods_down_and_waits_until_they_fit() {
    let top = one_way(Anchor::Plain.segments());
    let mut s = anchored();
    let mut yard = yard(1, 0, 2);
    yard.kind = Pod::Crystal;
    yard.blocked = true;
    s.run(AT(), top * 3, &mut yard);
    assert_eq!((yard.delivered, yard.pods, s.hauling_down()), (1, 1, 0));
    assert!(yard.unloaded.is_empty() && s.cars[0].is_some());
    yard.blocked = false;
    // 站上收不下时原舱带回。
    s.run(AT(), 1, &mut yard);
    yard.full = true;
    s.run(AT(), top * 3, &mut yard);
    assert_eq!(yard.unloaded, [Down::Goods, Down::Pod]);
}

#[test]
fn the_dock_takes_four_sections_then_opens_probe_and_assembly() {
    let round = one_way(Anchor::Plain.segments()) * 2;
    let mut s = anchored();
    let mut io = yard(1, 0, 1);
    io.kind = Pod::Probe;
    s.run(AT(), round, &mut io);
    assert_eq!(io.pods, 1, "船坞没建好不发探测器");
    io.kind = Pod::Dock;
    io.pods = 9;
    s.run(AT(), round * 6, &mut io);
    assert_eq!((s.dock, io.pods, io.delivered), (4, 5, 0));
    io.kind = Pod::Assembly;
    io.pods = 1;
    s.run(AT(), round, &mut io);
    assert_eq!(io.pods, 1, "没穿导电芯吊不下大件");
    s.core = true;
    s.run(AT(), round, &mut io);
    assert_eq!((io.pods, io.delivered), (0, 1));
    assert_eq!(io.unloaded, [Down::Goods]);
}
