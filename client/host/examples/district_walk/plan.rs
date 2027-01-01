//! 有界寻路。原生碰撞盒用于生成候选落脚点，运动验证仍须逐刻经过。
use super::{Bounds, Door, Stop, EXACT_DISTANCE_AREA};
use mw_player::collide::{any_solid, body_liquid, cell_boxes, supported};
use mw_player::{Aabb, CellVec, PlayerConfig, VoxelView};
use mw_world::Coord;
use serde_json::{json, Value};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

const MAX_VISITED: usize = 100_000;
const CARDINAL: [[Coord; 2]; 4] = [[-1, 0], [1, 0], [0, -1], [0, 1]];

struct GoalDistances {
    bounds: Bounds,
    step: usize,
    width: usize,
    cells: Vec<u16>,
}

impl GoalDistances {
    fn new(bounds: Bounds) -> Self {
        let step = if bounds.area() > EXACT_DISTANCE_AREA {
            16
        } else {
            1
        };
        let width = ((bounds.x_max - bounds.x_min) as usize).div_ceil(step);
        let depth = ((bounds.z_max - bounds.z_min) as usize).div_ceil(step);
        Self {
            bounds,
            step,
            width,
            cells: vec![u16::MAX; width * depth],
        }
    }

    fn index(&self, at: Stop) -> usize {
        let x = (at.x - self.bounds.x_min) as usize / self.step;
        let z = (at.z - self.bounds.z_min) as usize / self.step;
        z * self.width + x
    }

    fn estimate(&self, at: Stop) -> u32 {
        let coarse = usize::from(self.cells[self.index(at)]);
        // 两坐标分别可能贴近粗格相对的边，扣除每个轴上最大的格内差值。
        (coarse * self.step).saturating_sub(2 * (self.step - 1)) as u32 * 10
    }
}

pub(super) type Edge = (Stop, Stop);

pub(super) struct Path {
    pub(super) stops: Vec<Stop>,
    pub(super) door: Door,
}

pub(super) fn standable(view: &impl VoxelView, cfg: &PlayerConfig, at: Stop) -> bool {
    let feet = at.feet();
    let body = Aabb::from_feet(feet, cfg.radius, cfg.height);
    body_liquid(view, feet) == (None, false)
        && !any_solid(view, &body)
        && supported(view, &body, 0.01)
}

pub(super) struct Planner<'a, V> {
    view: &'a V,
    cfg: &'a PlayerConfig,
    bounds: Bounds,
    goals: HashMap<Stop, Vec<Door>>,
    distance: Option<GoalDistances>,
    unusable: Vec<Value>,
    search_limit: bool,
    columns: HashMap<(Coord, Coord, Coord), Vec<Stop>>,
}

impl<'a, V: VoxelView> Planner<'a, V> {
    pub(super) fn new(view: &'a V, cfg: &'a PlayerConfig, doors: &[Door], bounds: Bounds) -> Self {
        let mut planner = Self {
            view,
            cfg,
            bounds,
            goals: HashMap::new(),
            distance: None,
            unusable: Vec::new(),
            search_limit: false,
            columns: HashMap::new(),
        };
        for &door in doors {
            let [x, z] = door.outside_xz;
            let outside = planner.nearby(x, z, door.threshold.y_mm);
            let bad = [door.threshold, door.inside]
                .into_iter()
                .find(|&at| !standable(view, cfg, at));
            if let Some(at) = bad.or_else(|| {
                outside.is_empty().then_some(Stop {
                    x,
                    z,
                    ..door.threshold
                })
            }) {
                planner
                    .unusable
                    .push(json!({"door_index": door.index, "at": at.feet().to_array()}));
                continue;
            }
            for at in outside {
                planner.goals.entry(at).or_default().push(door);
            }
        }
        if bounds != Bounds::LEGACY && !planner.goals.is_empty() {
            planner.distance = Some(planner.goal_distances());
        }
        planner
    }

    fn goal_distances(&self) -> GoalDistances {
        // 在有界格网上求到最近门外落脚格的曼哈顿距离。
        let mut result = GoalDistances::new(self.bounds);
        for &goal in self.goals.keys() {
            let i = result.index(goal);
            result.cells[i] = 0;
        }
        let width = result.width;
        let distance = &mut result.cells;
        for row in distance.chunks_exact_mut(width) {
            for x in 1..width {
                row[x] = row[x].min(row[x - 1].saturating_add(1));
            }
            for x in (0..width - 1).rev() {
                row[x] = row[x].min(row[x + 1].saturating_add(1));
            }
        }
        for i in width..distance.len() {
            distance[i] = distance[i].min(distance[i - width].saturating_add(1));
        }
        for i in (0..distance.len() - width).rev() {
            distance[i] = distance[i].min(distance[i + width].saturating_add(1));
        }
        result
    }

    fn priority(&self, at: Stop, cost: u32) -> (u32, Reverse<u32>, Stop) {
        let estimate = self.distance.as_ref().map_or(0, |d| d.estimate(at));
        (cost + estimate, Reverse(cost), at)
    }

    pub(super) fn search_limit(&self) -> bool {
        self.search_limit
    }

    pub(super) fn into_unusable(self) -> Vec<Value> {
        self.unusable
    }

    fn nearby(&mut self, x: Coord, z: Coord, y_mm: i64) -> Vec<Stop> {
        if !self.bounds.contains(x, z) {
            return Vec::new();
        }
        let base = y_mm.div_euclid(1000);
        let cached = self.columns.entry((x, base, z)).or_insert_with(|| {
            let mut result = Vec::new();
            for y in (base - 2).max(0)..=(base + 1).min(381) {
                for face in cell_boxes(self.view, CellVec::new(x, y, z)) {
                    if face.min.x < 0.5 && face.max.x > 0.5 && face.min.z < 0.5 && face.max.z > 0.5
                    {
                        let top = y * 1000 + (face.max.y * 1000.0).round() as i64;
                        let at = Stop { x, y_mm: top, z };
                        if standable(self.view, self.cfg, at) {
                            result.push(at);
                        }
                    }
                }
            }
            result.sort_unstable();
            result.dedup();
            result
        });
        cached
            .iter()
            .copied()
            .filter(|at| at.y_mm.abs_diff(y_mm) <= 1000)
            .collect()
    }

    pub(super) fn search(&mut self, start: Stop, banned: &HashSet<Edge>) -> Option<Path> {
        if self.goals.is_empty() {
            return None;
        }
        let mut queue = BinaryHeap::from([Reverse(self.priority(start, 0))]);
        let mut visited = HashMap::from([(start, (0_u32, start))]);
        let visit_limit = if self.distance.is_some() {
            self.bounds.area().clamp(MAX_VISITED, 500_000)
        } else {
            MAX_VISITED
        };
        while let Some(Reverse((_, Reverse(cost), at))) = queue.pop() {
            if visited[&at].0 != cost {
                continue;
            }
            if let Some(door) = self.goals.get(&at).and_then(|doors| {
                doors.iter().find(|door| {
                    !banned.contains(&(at, door.threshold))
                        && !banned.contains(&(door.threshold, door.inside))
                })
            }) {
                let mut stops = vec![at];
                let mut cursor = at;
                while cursor != start {
                    cursor = visited[&cursor].1;
                    stops.push(cursor);
                }
                stops.reverse();
                stops.extend([door.threshold, door.inside]);
                return Some(Path { stops, door: *door });
            }
            if visited.len() >= visit_limit {
                self.search_limit = true;
                return None;
            }
            for [dx, dz] in CARDINAL {
                for next in self.nearby(at.x + dx, at.z + dz, at.y_mm) {
                    let lift = next.y_mm - at.y_mm;
                    let cost = cost
                        + if lift > 600 {
                            21
                        } else if lift == 0 {
                            10
                        } else {
                            12
                        };
                    if !banned.contains(&(at, next))
                        && visited.get(&next).is_none_or(|prior| cost < prior.0)
                    {
                        visited.insert(next, (cost, at));
                        queue.push(Reverse(self.priority(next, cost)));
                    }
                }
            }
        }
        None
    }
}
