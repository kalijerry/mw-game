//! 固定步推进：炮塔转动和装填，炮弹飞行和命中。

use crate::gunnery::{Breech, Gunnery, Shell, ShellId};
use crate::march::{march, overlaps, Touch};
use crate::point::WorldPoint;
use crate::scene::{Event, Hull, HullId, Medium, Terrain};
use crate::spec::{MAX_LIFE_STEPS, STEP_HZ};
use mw_armor::shell::ShellImpact;
use mw_coord::{coord, Coord};

/// 命中射线从命中点往回退多少，保证装甲规则打到同一格。
const BACK_OFF: f64 = 0.01;

/// 从已命中的格子沿弹道向船内逐格遍历。回调返回真时停止。
/// 首格用碰撞结果，避免射线起点的回退量或坐标取整把船外一格算进去。
pub fn trace_impact(first: [i32; 3], impact: &ShellImpact, mut stop: impl FnMut([i32; 3]) -> bool) {
    if stop(first) {
        return;
    }
    let dir = impact.ray_dir.map(f64::from);
    let start = [0, 1, 2].map(|i| {
        let lo = f64::from(first[i]);
        let inside = lo + 1.0 - (lo.abs() + 1.0) * f64::EPSILON;
        (f64::from(impact.ray_origin[i]) + dir[i] * BACK_OFF).clamp(lo, inside)
    });
    // 保持原有的 16 格船内射程上限，使用和飞行碰撞相同的过格顺序。
    march(start, dir.map(|v| v.clamp(-1.0, 1.0) * 16.0), |p| {
        p != first && stop(p)
    });
}

impl Gunnery {
    /// 推进到游戏时间 `ms`（本局起点为 0），返回期间发生的事。时间倒退时什么都不做。
    ///
    /// `hulls` 的顺序不影响结果。
    pub fn advance_to(
        &mut self,
        ms: u64,
        terrain: &dyn Terrain,
        hulls: &[&dyn Hull],
    ) -> Vec<Event> {
        let target = (u128::from(ms) * u128::from(STEP_HZ) / 1000) as u64;
        let mut hulls = hulls.to_vec();
        hulls.sort_by_key(|h| h.id());
        let mut events = Vec::new();
        while self.step < target {
            self.work_turrets(&mut events);
            self.move_shells(terrain, &hulls, &mut events);
            self.step += 1;
        }
        events
    }

    fn work_turrets(&mut self, events: &mut Vec<Event>) {
        for (id, t) in &mut self.turrets {
            let traverse = t.mount.traverse_rate();
            let elevate = t.mount.caliber().spec().elevate;
            t.yaw += (t.goal_yaw - t.yaw).clamp(-traverse, traverse);
            t.pitch += (t.goal_pitch - t.pitch).clamp(-elevate, elevate);
            if let Breech::Loading { ammo, left } = t.breech {
                t.breech = if left <= 1 {
                    events.push(Event::Loaded { turret: *id });
                    Breech::Loaded(ammo)
                } else {
                    Breech::Loading {
                        ammo,
                        left: left - 1,
                    }
                };
            }
        }
    }

    fn move_shells(&mut self, terrain: &dyn Terrain, hulls: &[&dyn Hull], events: &mut Vec<Event>) {
        let step = self.step;
        let books = &mut self.books;
        self.shells.retain(|id, shell| {
            let ended = advance_one(*id, shell, step, terrain, hulls, events);
            if ended {
                books.entry(shell.round).or_default()[1] += 1;
            }
            !ended
        });
    }
}

/// 这一步里最先碰到的船。
struct Struck<'a> {
    touch: Touch,
    hull: &'a dyn Hull,
    /// 线段在该船局部坐标里的起点和位移。
    start: [f64; 3],
    delta: [f64; 3],
}

/// 入水瞬间速度剩下的比例。
const WATER_SLOWING: f64 = 0.5;

/// 让一发弹走一步；返回真表示它的飞行结束了。
fn advance_one(
    id: ShellId,
    shell: &mut Shell,
    step: u64,
    terrain: &dyn Terrain,
    hulls: &[&dyn Hull],
    events: &mut Vec<Event>,
) -> bool {
    let from = shell.flight.at;
    let by = shell.flight.step(shell.round.caliber.spec().drag);
    let to = shell.flight.at;
    let mut struck: Option<Struck> = None;
    let owner: HullId = shell.owner;
    let mut inside_owner = false;
    for &hull in hulls {
        let a = local(hull, step, from);
        let b = local(hull, step + 1, to);
        let near = overlaps(a, b, hull.bounds());
        if hull.id() == owner && !shell.clear {
            inside_owner |= near;
            continue;
        }
        if !near {
            continue;
        }
        let delta = [0, 1, 2].map(|i| b[i] - a[i]);
        if let Some(touch) = march(a, delta, |c| hull.solid(c)) {
            if struck.as_ref().is_none_or(|s| touch.t < s.touch.t) {
                struck = Some(Struck {
                    touch,
                    hull,
                    start: a,
                    delta,
                });
            }
        }
    }
    shell.clear |= !inside_owner;

    let absolute = |c: [i32; 3]| [0, 1, 2].map(|i| from.cell[i].saturating_add(coord(c[i])));
    let wet = shell.water_left.is_some();
    let ground = march(from.off, by, |c| match terrain.medium(absolute(c)) {
        Medium::Air => false,
        Medium::Water => !wet,
        Medium::Solid => true,
    });
    // 同一步里地形和船都碰到时取先到的；同时到达算打中船。
    let ground = ground.filter(|g| struck.as_ref().is_none_or(|s| g.t < s.touch.t));
    let reached = ground
        .as_ref()
        .map(|g| g.t)
        .or(struck.as_ref().map(|s| s.touch.t));
    if let Some(left) = shell.water_left {
        let path = by.iter().map(|v| v * v).sum::<f64>().sqrt() * reached.unwrap_or(1.0);
        if path > left {
            events.push(Event::Sunk { shell: id });
            return true;
        }
        shell.water_left = Some(left - path);
    }
    let round = shell.round;
    if let Some(g) = ground {
        let cell: [Coord; 3] = absolute(g.cell);
        let at = from.moved(by.map(|v| v * g.t));
        if terrain.medium(cell) != Medium::Water {
            events.push(Event::Ground {
                shell: id,
                cell,
                at,
                round,
            });
            return true;
        }
        events.push(Event::Splash {
            shell: id,
            at,
            round,
        });
        // 停在刚入水处，下一步从水里接着走。
        shell.flight.at = at.moved(by.map(|v| v * 1e-6));
        shell.flight.velocity = shell.flight.velocity.map(|v| v * WATER_SLOWING);
        let range = round.spec().water_range;
        shell.water_left = Some(range);
        shell.age += 1;
        return range <= 0.0;
    }
    if let Some(Struck {
        touch,
        hull,
        start,
        delta,
    }) = struck
    {
        let at = from.moved(by.map(|v| v * touch.t));
        let hit = [0, 1, 2].map(|i| start[i] + delta[i] * touch.t);
        events.push(Event::Hit {
            shell: id,
            hull: hull.id(),
            cell: touch.cell,
            face: touch.face,
            at,
            round,
            impact: impact(shell, hit, delta),
        });
        return true;
    }
    shell.age += 1;
    if shell.age < MAX_LIFE_STEPS {
        return false;
    }
    events.push(Event::Expired { shell: id });
    true
}

/// 世界点换到某步姿态下的船体局部坐标。
fn local(hull: &dyn Hull, step: u64, point: WorldPoint) -> [f64; 3] {
    let pose = hull.pose(step);
    pose.way_in(point.from_origin(pose.at))
}

/// 船体局部的位移除以步长就是相对撞击速度，移动和转动的船都算在内。
fn impact(shell: &Shell, hit: [f64; 3], delta: [f64; 3]) -> ShellImpact {
    let length = delta.iter().map(|v| v * v).sum::<f64>().sqrt();
    let dir = if length > 0.0 {
        delta.map(|v| v / length)
    } else {
        [0.0, -1.0, 0.0]
    };
    let spec = shell.round.spec();
    let speed = length * f64::from(STEP_HZ);
    let ratio = spec
        .reference_speed
        .map_or(1.0, |r| (speed / r).clamp(0.0, 1.5)) as f32;
    ShellImpact {
        kind: shell.round.kind(),
        ray_origin: [0, 1, 2].map(|i| (hit[i] - dir[i] * BACK_OFF) as f32),
        ray_dir: dir.map(|v| v as f32),
        impulse_mag: spec.impulse * ratio,
        penetration: spec.penetration * ratio,
        blast_radius: spec.blast_radius,
        contact_duration_s: spec.contact_s,
    }
}
