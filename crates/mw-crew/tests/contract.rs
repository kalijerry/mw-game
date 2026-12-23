use mw_command::Area;
use mw_coord::Coord;
use mw_crew::{plan, Crew, Job, Outcome, Robots, Site, Stall, Task, DRONES, TRUCKS};

struct Record {
    done: Vec<Task>,
    stock: u32,
    robots: Robots,
}

impl Site for Record {
    fn work(&mut self, task: Task) -> Outcome {
        if task.fill {
            if self.stock == 0 {
                return Outcome::Stall(Stall::NoMaterial);
            }
            self.stock -= 1;
        }
        self.done.push(task);
        Outcome::Done
    }

    fn robots(&mut self) -> Robots {
        self.robots
    }

    fn standable(&self, cell: [Coord; 3]) -> bool {
        self.robots.ground > 0 && cell[1] == 1
    }
}

fn record(stock: u32) -> Record {
    Record {
        done: Vec::new(),
        stock,
        robots: Robots::default(),
    }
}

fn run(crew: &mut Crew, site: &mut Record, ms: u32, total: u32) {
    for _ in 0..total / ms {
        crew.advance(ms, site);
    }
}

#[test]
fn dig_goes_top_down_and_fill_bottom_up() {
    let area = Area::drag([0, 0], [1, 1]);
    let dig = plan(area, Job::Dig(2), |_, _| Some(10));
    assert_eq!(dig.len(), 8);
    assert!(dig[..4].iter().all(|t| t.pos[1] == 10 && !t.fill));
    let fill = plan(area, Job::Fill(2), |x, _| (x == 0).then_some(10));
    assert_eq!(fill.len(), 4);
    assert_eq!((fill[0].pos[1], fill[3].pos[1]), (11, 12));
}

#[test]
fn level_cuts_high_columns_and_fills_low_ones() {
    let area = Area::drag([0, 0], [2, 0]);
    let tasks = plan(area, Job::Level(10), |x, _| Some(8 + 2 * x));
    let ys = |fill| -> Vec<(Coord, Coord)> {
        tasks
            .iter()
            .filter(|t| t.fill == fill)
            .map(|t| (t.pos[0], t.pos[1]))
            .collect()
    };
    assert_eq!(ys(false), [(2, 12), (2, 11)]);
    assert_eq!(ys(true), [(0, 9), (0, 10)]);
}

#[test]
fn drones_take_time_and_frame_rate_does_not_matter() {
    let tasks = plan(Area::drag([4, 4], [9, 9]), Job::Dig(1), |_, _| Some(0));
    let (mut a, mut b) = (Crew::default(), Crew::default());
    let (mut sa, mut sb) = (record(0), record(0));
    a.order([0, 0, 0], tasks.clone());
    b.order([0, 0, 0], tasks);
    a.advance(100, &mut sa);
    assert!(sa.done.is_empty(), "not instant");
    a.advance(100, &mut sa);
    run(&mut a, &mut sa, 100, 1800);
    run(&mut b, &mut sb, 20, 2000);
    assert_eq!(sa.done, sb.done);
    assert!(!sa.done.is_empty() && sa.done.len() < 36);
    run(&mut a, &mut sa, 100, 60_000);
    assert_eq!((sa.done.len(), a.remaining(), a.home()), (36, 0, None));
}

#[test]
fn missing_material_stalls_once_and_resumes() {
    let tasks = plan(Area::drag([0, 0], [2, 0]), Job::Fill(1), |_, _| Some(0));
    let (mut crew, mut site) = (Crew::default(), record(1));
    crew.order([0, 0, 0], tasks);
    run(&mut crew, &mut site, 50, 5000);
    assert_eq!(crew.take_new_stall(), Some(Stall::NoMaterial));
    run(&mut crew, &mut site, 50, 5000);
    assert_eq!(crew.take_new_stall(), None);
    assert_eq!((site.done.len(), crew.remaining()), (1, 2));
    site.stock = 5;
    run(&mut crew, &mut site, 50, 10_000);
    assert_eq!((site.done.len(), crew.stall(), site.stock), (3, None, 3));
}

/// 挖一片地要多少毫秒，仓里放着 `robots`。
fn dig_time(robots: Robots) -> u32 {
    let tasks = plan(Area::drag([4, 4], [15, 15]), Job::Dig(1), |_, _| Some(0));
    let (mut crew, mut site) = (Crew::default(), record(0));
    site.robots = robots;
    crew.order([0, 0, 0], tasks);
    let mut ms = 0;
    while crew.remaining() > 0 {
        crew.advance(50, &mut site);
        ms += 50;
        assert!(ms < 600_000);
    }
    assert_eq!(site.done.len(), 144);
    ms
}

#[test]
fn robots_in_the_depot_join_the_crew_and_leave_when_taken_out() {
    let alone = dig_time(Robots::default());
    let helped = dig_time(Robots { air: 8, ground: 0 });
    assert!(helped * 2 < alone, "{helped} {alone}");

    let tasks = plan(Area::drag([4, 4], [30, 30]), Job::Dig(1), |_, _| Some(0));
    let (mut crew, mut site) = (Crew::default(), record(0));
    let count = |c: &Crew| (c.drones().count(), c.trucks().count());
    site.robots = Robots { air: 3, ground: 2 };
    crew.order([0, 0, 0], tasks);
    run(&mut crew, &mut site, 50, 50);
    assert_eq!(count(&crew), (DRONES + 3, TRUCKS + 2));
    let mut spots: Vec<_> = crew
        .trucks()
        .map(|t| t.0.to_array().map(f64::to_bits))
        .collect();
    spots.sort_unstable();
    spots.dedup();
    assert_eq!(spots.len(), TRUCKS + 2, "两辆车叠在一起");
    // 放得再多也有上限；全拿走以后，手上的活干完就收。
    site.robots = Robots {
        air: 999,
        ground: 999,
    };
    run(&mut crew, &mut site, 50, 2_000);
    let (air, ground) = (Robots::MOST.air as usize, Robots::MOST.ground as usize);
    assert_eq!(count(&crew), (DRONES + air, TRUCKS + ground));
    site.robots = Robots { air: 0, ground: 1 };
    crew.set_standby(true);
    run(&mut crew, &mut site, 50, 120_000);
    assert_eq!(count(&crew), (DRONES, TRUCKS + 1));
    assert_eq!((site.done.len(), crew.remaining()), (27 * 27, 0));
}
