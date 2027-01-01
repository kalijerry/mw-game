//! 跨模块接线集成测试：命令编解码、规划、仓库规则、停工/重排、搬运、区块保活与远坐标一致性。

use mw_command::Area;
use mw_coord::{coord, Coord, HORIZONTAL_LIMIT};
use mw_crew::{
    depot_cells, is_working, nearest_depot, pick_held, plan, survey_top, working_mark, Crew, Haul,
    Job, Order, Outcome, Site, Stall, Task, BUILDER_ITEM, CARRIER_ITEM, DEPOT_BLOCK, DEPOT_REACH,
    DRONES, DRONE_KIND, MAX_HELD, MAX_LAYERS, TRUCK_KIND,
};
use std::collections::{BTreeSet, HashSet, VecDeque};

struct WiringSite {
    done: Vec<Task>,
    skipped: Vec<Task>,
    unloaded_once: BTreeSet<[Coord; 3]>,
    skip_cells: BTreeSet<[Coord; 3]>,
    work_stall: Option<Stall>,
    pending_hauls: VecDeque<Haul>,
    delivered: Vec<u64>,
    carried_seen: Vec<Vec<u64>>,
    haul_stall: Option<Stall>,
    ground_y: Option<Coord>,
}

impl WiringSite {
    fn new() -> Self {
        Self {
            done: Vec::new(),
            skipped: Vec::new(),
            unloaded_once: BTreeSet::new(),
            skip_cells: BTreeSet::new(),
            work_stall: None,
            pending_hauls: VecDeque::new(),
            delivered: Vec::new(),
            carried_seen: Vec::new(),
            haul_stall: None,
            ground_y: None,
        }
    }

    fn finished_set(&self) -> BTreeSet<[Coord; 3]> {
        self.done
            .iter()
            .chain(&self.skipped)
            .map(|t| t.pos)
            .collect()
    }
}

impl Site for WiringSite {
    fn work(&mut self, task: Task) -> Outcome {
        if let Some(why) = self.work_stall {
            return Outcome::Stall(why);
        }
        if self.unloaded_once.remove(&task.pos) {
            return Outcome::Unloaded;
        }
        if self.skip_cells.contains(&task.pos) {
            self.skipped.push(task);
            return Outcome::Skip;
        }
        self.done.push(task);
        Outcome::Done
    }

    fn haul(&mut self, carried: &[u64]) -> Result<Option<Haul>, Stall> {
        self.carried_seen.push(carried.to_vec());
        if let Some(why) = self.haul_stall {
            return Err(why);
        }
        let next = self
            .pending_hauls
            .iter()
            .position(|h| !carried.contains(&h.id))
            .and_then(|i| self.pending_hauls.remove(i));
        Ok(next)
    }

    fn deliver(&mut self, id: u64) {
        self.delivered.push(id);
    }

    fn standable(&self, cell: [Coord; 3]) -> bool {
        self.ground_y == Some(cell[1])
    }
}

fn step_ms(crew: &mut Crew, site: &mut WiringSite, total_ms: u32) {
    for _ in 0..total_ms / 50 {
        crew.advance(50, site);
    }
}

#[test]
fn wire_order_to_plan_and_pending_reload_conserves_tasks() {
    let base: Coord = 1_500_000;
    let area = Area {
        min: [base, base],
        max: [base + 3, base + 3],
    };
    let raw = Order::Work(vec![(area, Job::Dig(1)), (area, Job::Fill(1))]).encode();
    let Order::Work(items) = Order::decode(&raw).expect("valid wire order") else {
        panic!("expected Work order");
    };
    let post = [base - 3, 20, base];
    let depot_pos = [base - 3 + coord(DEPOT_REACH - 1), 20, base];
    let depot = nearest_depot(post, |p| p == depot_pos).expect("depot in reach");
    assert_eq!(depot, depot_pos);
    let top = survey_top(items[0].1, depot);
    assert_eq!(top, 60);

    let mut planned = Vec::new();
    for (a, j) in items {
        planned.extend(plan(a, j, |_, _| Some(20)));
    }
    assert_eq!(planned.len(), 32);

    let mut site = WiringSite::new();
    let mut crew = Crew::default();
    crew.order(depot, planned.clone());
    step_ms(&mut crew, &mut site, 1_500);
    assert!(!site.done.is_empty() && crew.remaining() > 0);

    let saved = crew.pending();
    assert_eq!(site.done.len() + saved.len(), planned.len());

    let mut reloaded = Crew::default();
    reloaded.order(depot, saved);
    step_ms(&mut reloaded, &mut site, 40_000);
    assert_eq!(reloaded.remaining(), 0);
    assert_eq!(reloaded.home(), None);
    assert_eq!(site.done.len(), planned.len());

    let mut seen_digs = BTreeSet::new();
    let mut seen_fills = BTreeSet::new();
    for t in &site.done {
        let bucket = if t.fill {
            &mut seen_fills
        } else {
            &mut seen_digs
        };
        assert!(bucket.insert(t.pos), "duplicate task executed: {:?}", t);
    }
    assert_eq!((seen_digs.len(), seen_fills.len()), (16, 16));
}

#[test]
fn standby_hauls_deduplicate_deliver_and_recover_from_stall() {
    let home: [Coord; 3] = [0, 10, 0];
    let mut site = WiringSite::new();
    site.haul_stall = Some(Stall::DepotFull);
    site.pending_hauls.extend([
        Haul {
            id: 101,
            at: [4, 10, 0],
        },
        Haul {
            id: 102,
            at: [0, 10, 4],
        },
        Haul {
            id: 103,
            at: [-4, 10, 0],
        },
    ]);

    let mut crew = Crew::default();
    crew.order(home, Vec::new());
    crew.set_standby(true);
    step_ms(&mut crew, &mut site, 300);
    assert_eq!(crew.take_new_stall(), Some(Stall::DepotFull));
    step_ms(&mut crew, &mut site, 2_500);
    assert_eq!(crew.take_new_stall(), None);
    assert!(site.delivered.is_empty());

    site.haul_stall = None;
    step_ms(&mut crew, &mut site, 8_000);
    assert_eq!(crew.stall(), None);
    assert_eq!(crew.drones().count(), DRONES);
    assert_eq!(site.delivered.len(), 3);
    let unique_delivered: HashSet<u64> = site.delivered.iter().copied().collect();
    assert_eq!(unique_delivered, HashSet::from([101, 102, 103]));
    assert!(site.carried_seen.iter().any(|ids| ids.len() >= 2));

    crew.set_standby(false);
    step_ms(&mut crew, &mut site, 5_000);
    assert_eq!(crew.home(), None);
}

#[test]
fn outcome_skip_unloaded_and_depot_full_transitions_preserve_all_tasks() {
    let area = Area::drag([2, 0], [3, 1]);
    let tasks = plan(area, Job::Dig(1), |_, _| Some(5));
    assert_eq!(tasks.len(), 4);

    let mut site = WiringSite::new();
    site.skip_cells.insert([2, 5, 0]);
    site.unloaded_once.insert([3, 5, 1]);
    site.work_stall = Some(Stall::DepotFull);

    let mut crew = Crew::default();
    crew.order([0, 5, 0], tasks.clone());
    step_ms(&mut crew, &mut site, 2_000);
    assert_eq!(crew.stall(), Some(Stall::DepotFull));
    assert_eq!(crew.take_new_stall(), Some(Stall::DepotFull));
    assert_eq!(crew.remaining(), 4);

    site.work_stall = None;
    step_ms(&mut crew, &mut site, 10_000);
    assert_eq!(crew.stall(), None);
    assert_eq!(crew.remaining(), 0);
    assert_eq!(site.skipped.len(), 1);
    assert_eq!(site.done.len(), 3);
    let expected: BTreeSet<[Coord; 3]> = tasks.iter().map(|t| t.pos).collect();
    assert_eq!(site.finished_set(), expected);
}

#[test]
fn far_coord_depot_hold_units_and_home_switch_cancel_old_work() {
    let edge = Coord::try_from(HORIZONTAL_LIMIT).unwrap() - coord(4096);
    let depot = [edge, 12, -edge];
    let cells: HashSet<[Coord; 3]> = depot_cells(depot).collect();
    assert_eq!(cells.len(), 27);
    assert!(cells.contains(&[edge + 8, 20, -edge - 8]));
    assert!(cells.contains(&[edge - 8, 4, -edge + 8]));

    let far_depot = nearest_depot([edge - 5, 12, -edge], |p| p == depot);
    assert_eq!(far_depot, Some(depot));
    assert_eq!(
        nearest_depot([edge - coord(DEPOT_REACH + 1), 12, -edge], |p| p == depot),
        None
    );

    let kept: HashSet<[Coord; 2]> = HashSet::from([[edge, 1], [edge, 999]]);
    let sites: Vec<[Coord; 2]> = (0..150).map(|i| [edge, coord(i)]).collect();
    let held = pick_held(&[[edge, -1]], &sites, &kept);
    assert_eq!(held.len(), MAX_HELD);
    assert!(held.contains(&[edge, -1]));
    assert!(held.contains(&[edge, 1]));
    assert!(!held.contains(&[edge, 999]));
    assert!(pick_held(&[[edge, -1]], &[], &kept).is_empty());

    assert!(is_working(working_mark(true)));
    assert!(!is_working(working_mark(false)));
    assert!(!is_working(2));
    assert!(!DEPOT_BLOCK.is_empty() && !DRONE_KIND.is_empty() && !TRUCK_KIND.is_empty());
    assert!(!CARRIER_ITEM.is_empty() && !BUILDER_ITEM.is_empty());

    let mut crew = Crew::default();
    let mut site = WiringSite::new();
    let old = plan(Area::drag([0, 0], [1, 1]), Job::Dig(1), |_, _| Some(12));
    crew.order([0, 12, 0], old);
    let next = plan(
        Area {
            min: [edge, -edge],
            max: [edge + 1, -edge],
        },
        Job::Dig(1),
        |_, _| Some(12),
    );
    crew.order(depot, next.clone());
    assert_eq!(crew.home(), Some(depot));
    assert_eq!(crew.remaining(), next.len());
    step_ms(&mut crew, &mut site, 10_000);
    assert_eq!(site.done.len(), next.len());
    assert!(site.done.iter().all(|t| t.pos[0] >= edge));
}

#[test]
fn plan_clamps_layers_and_unreachable_truck_tasks_finish_deterministically() {
    let area = Area::drag([0, 0], [0, 0]);
    assert_eq!(plan(area, Job::Dig(0), |_, _| Some(10)).len(), 1);
    assert_eq!(
        plan(area, Job::Dig(MAX_LAYERS + 20), |_, _| Some(40)).len(),
        MAX_LAYERS as usize
    );
    assert_eq!(plan(area, Job::Fill(0), |_, _| Some(10)).len(), 1);
    assert_eq!(
        plan(area, Job::Fill(MAX_LAYERS + 20), |_, _| Some(10)).len(),
        MAX_LAYERS as usize
    );

    // 地面在 y=0，目标高度 y=20 超出工程车伸臂，全部任务应由飞行机确定性完成。
    let run = || {
        let tasks = plan(Area::drag([2, 2], [4, 4]), Job::Dig(1), |_, _| Some(20));
        let mut site = WiringSite::new();
        site.ground_y = Some(0);
        let mut crew = Crew::default();
        crew.order([0, 0, 0], tasks);
        step_ms(&mut crew, &mut site, 20_000);
        assert_eq!(crew.remaining(), 0);
        site.done
    };
    let a = run();
    let b = run();
    assert_eq!(a.len(), 9);
    assert_eq!(a, b);
}
