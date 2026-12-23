//! 村民的走动与避障：复用 `mw_behavior` 的闲逛、涉水与转向，回落脚点途中遇墙或水做有界寻路绕行。
//!
//! 规则纯函数、无额外状态、只依赖整数坐标与游戏时刻，单机与联机共用同一份实现。

use mw_behavior::{
    heading_of, standable_feet, steer, wander, wet, Cells, Heading, Stride, Wanderer,
};
use mw_coord::{coord, delta, gap_sq, Coord};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// 村民半身宽，毫米。
pub const VILLAGER_HALF_WIDTH_MM: i32 = 300;
/// 村民身高，毫米。
pub const VILLAGER_HEIGHT_MM: i32 = 1_700;
/// 村民行走速度，毫米每秒。
pub const VILLAGER_SPEED_MM_S: i64 = 700;
/// 离落脚点超过这段水平距离就开始往回走，毫米。
pub const VILLAGER_ROAM_MM: i64 = 5_000;
/// 单机与联机推进村民的固定步长，毫秒。
pub const VILLAGER_STEP_MS: u64 = 50;

/// 有界直线试探最多检查的步数。
const MAX_LINE_STEPS: usize = 24;
/// 寻路相对起终点包围框向外扩多少格。
const SEARCH_MARGIN: i32 = 10;
/// 寻路允许相对起点偏离的最大水平距离，格。
const MAX_SEARCH_SPAN: i32 = 24;
/// 寻路允许相对起点的最大高低差，格。
const MAX_DY: i32 = 4;
/// 单次寻路最多展开的格点数。
const MAX_NODES: usize = 512;
/// 四个水平邻格方向。
const CARDINALS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// 一位村民的移动身份参数。
#[derive(Clone, Copy, Debug)]
pub struct Walker {
    /// 世界种子。
    pub seed: u64,
    /// 生物编号。
    pub id: u64,
}

/// 推进一位村民 `dt_ms` 毫秒，返回新脚位（毫米）与新朝向（毫度）。
///
/// - 踩在水里或掉进水里时交给 `mw_behavior::wander` 优先游回最近岸边并上岸；
/// - 离 `home` 未超出 [`VILLAGER_ROAM_MM`] 时按闲逛规则走走停停，绕开墙、悬崖与水；
/// - 超出 [`VILLAGER_ROAM_MM`] 时返回 `home`：直线畅通就直走，受阻则用有界寻路绕开墙与水，
///   再由 `mw_behavior::steer` 做身体净空与水体检查。
pub fn walk_villager(
    who: Walker,
    home: [Coord; 3],
    now_ms: u64,
    dt_ms: u64,
    feet_mm: [Coord; 3],
    yaw_mdeg: i32,
    cells: &Cells<'_>,
) -> ([Coord; 3], i32) {
    let wanderer = Wanderer {
        seed: who.seed,
        id: who.id,
        speed_mm_s: VILLAGER_SPEED_MM_S,
        half_width_mm: VILLAGER_HALF_WIDTH_MM,
    };
    if dt_ms == 0 || wet(cells, feet_mm) {
        return wander(wanderer, now_ms, dt_ms, feet_mm, yaw_mdeg, cells);
    }
    let home_mm = [
        home[0] * 1_000 + 500,
        home[1] * 1_000,
        home[2] * 1_000 + 500,
    ];
    let dist_sq =
        i128::from(gap_sq(feet_mm[0], home_mm[0])) + i128::from(gap_sq(feet_mm[2], home_mm[2]));
    if dist_sq <= i128::from(VILLAGER_ROAM_MM * VILLAGER_ROAM_MM) {
        return wander(wanderer, now_ms, dt_ms, feet_mm, yaw_mdeg, cells);
    }
    let start = feet_mm.map(|v| v.div_euclid(1_000));
    let direct_want = scaled_heading(home_mm[0] - feet_mm[0], home_mm[2] - feet_mm[2])
        .unwrap_or_else(|| Heading::from_yaw(yaw_mdeg));
    let want = if line_walkable(cells, start, home) {
        direct_want
    } else if let Some(next) = next_waypoint(cells, start, home) {
        let wx = next[0] * 1_000 + 500 - feet_mm[0];
        let wz = next[2] * 1_000 + 500 - feet_mm[2];
        scaled_heading(wx, wz).unwrap_or(direct_want)
    } else {
        direct_want
    };
    let stride = Stride {
        half_width_mm: VILLAGER_HALF_WIDTH_MM,
        length_mm: VILLAGER_SPEED_MM_S * dt_ms as i64 / 1_000,
        drop: 1,
    };
    let facing = Heading::from_yaw(yaw_mdeg);
    match steer(cells, feet_mm, facing, want, stride) {
        Some((next, heading)) => (next, heading.yaw_mdeg()),
        None => (feet_mm, want.yaw_mdeg()),
    }
}

fn scaled_heading(mut dx: i64, mut dz: i64) -> Option<Heading> {
    while dx.unsigned_abs().max(dz.unsigned_abs()) > 1_000_000 {
        dx >>= 1;
        dz >>= 1;
    }
    heading_of(dx, dz)
}

fn is_open(cells: &Cells<'_>, p: [Coord; 3]) -> bool {
    cells(p).is_some_and(|c| !c.solid && !c.liquid)
}

/// 从可站立的 `cur` 迈向相邻水平格 `(nx, nz)` 时的脚位；拒收液体、墙体、悬挑顶板与过深落差。
fn step_standable(cells: &Cells<'_>, cur: [Coord; 3], nx: Coord, nz: Coord) -> Option<[Coord; 3]> {
    let next = standable_feet(cells, nx, nz, cur[1] + 1, 2)?;
    if next[1] > cur[1] && !is_open(cells, [cur[0], cur[1] + 2, cur[2]]) {
        return None;
    }
    if next[1] < cur[1] && !is_open(cells, [nx, cur[1] + 1, nz]) {
        return None;
    }
    Some(next)
}

/// 四邻接直线试探：最多查 [`MAX_LINE_STEPS`] 格，全部可站立且无水无墙才返回真。
fn line_walkable(cells: &Cells<'_>, start: [Coord; 3], goal: [Coord; 3]) -> bool {
    let step_x = (goal[0] - start[0]).signum();
    let step_z = (goal[2] - start[2]).signum();
    let ax = (goal[0] - start[0]).unsigned_abs() as i128;
    let az = (goal[2] - start[2]).unsigned_abs() as i128;
    let (mut cx, mut cz) = (0_i128, 0_i128);
    let mut cur = start;
    for _ in 0..MAX_LINE_STEPS {
        if cur[0] == goal[0] && cur[2] == goal[2] {
            return (cur[1] - goal[1]).abs() <= 1;
        }
        let (nx, nz) = if cx == ax {
            cz += 1;
            (cur[0], cur[2] + step_z)
        } else if cz == az || (2 * cx + 1) * az <= (2 * cz + 1) * ax {
            cx += 1;
            (cur[0] + step_x, cur[2])
        } else {
            cz += 1;
            (cur[0], cur[2] + step_z)
        };
        let Some(next) = step_standable(cells, cur, nx, nz) else {
            return false;
        };
        cur = next;
    }
    true
}

#[derive(Clone, Copy)]
struct Node {
    offset: [i32; 3],
    parent: Option<usize>,
    g: u32,
}

fn manhattan(a: [i32; 3], b: [i32; 3]) -> u32 {
    a[0].abs_diff(b[0]) + a[2].abs_diff(b[2])
}

/// 以相对起点的整数偏移做有界 A*，返回通往 `goal` 的第一步脚位格。
fn next_waypoint(cells: &Cells<'_>, start: [Coord; 3], goal: [Coord; 3]) -> Option<[Coord; 3]> {
    let goal_dx = delta(goal[0], start[0]).clamp(-MAX_SEARCH_SPAN, MAX_SEARCH_SPAN);
    let goal_dz = delta(goal[2], start[2]).clamp(-MAX_SEARCH_SPAN, MAX_SEARCH_SPAN);
    let target = [goal_dx, 0, goal_dz];
    let min_x = 0.min(goal_dx) - SEARCH_MARGIN;
    let max_x = 0.max(goal_dx) + SEARCH_MARGIN;
    let min_z = 0.min(goal_dz) - SEARCH_MARGIN;
    let max_z = 0.max(goal_dz) + SEARCH_MARGIN;

    let mut nodes = Vec::with_capacity(64);
    nodes.push(Node {
        offset: [0, 0, 0],
        parent: None,
        g: 0,
    });
    let mut best_g = BTreeMap::new();
    best_g.insert([0, 0, 0], 0_u32);
    let mut open = BinaryHeap::new();
    let h0 = manhattan([0, 0, 0], target);
    open.push(Reverse((h0, h0, 0_usize)));

    while let Some(Reverse((_, _, idx))) = open.pop() {
        let node = nodes[idx];
        if best_g.get(&node.offset).copied() != Some(node.g) {
            continue;
        }
        let world_pos = [
            start[0] + coord(node.offset[0]),
            start[1] + coord(node.offset[1]),
            start[2] + coord(node.offset[2]),
        ];
        if world_pos[0] == goal[0] && world_pos[2] == goal[2] && (world_pos[1] - goal[1]).abs() <= 1
        {
            let mut step = idx;
            while let Some(p) = nodes[step].parent {
                if p == 0 {
                    let off = nodes[step].offset;
                    return Some([
                        start[0] + coord(off[0]),
                        start[1] + coord(off[1]),
                        start[2] + coord(off[2]),
                    ]);
                }
                step = p;
            }
            return None;
        }
        if nodes.len() >= MAX_NODES {
            break;
        }
        for (dx, dz) in CARDINALS {
            let nx = node.offset[0] + dx;
            let nz = node.offset[2] + dz;
            if nx < min_x || nx > max_x || nz < min_z || nz > max_z {
                continue;
            }
            let Some(next_world) =
                step_standable(cells, world_pos, start[0] + coord(nx), start[2] + coord(nz))
            else {
                continue;
            };
            let ny = delta(next_world[1], start[1]);
            if ny.abs() > MAX_DY {
                continue;
            }
            let next_off = [nx, ny, nz];
            let ng = node.g + 1;
            if best_g.get(&next_off).is_some_and(|&old| old <= ng) {
                continue;
            }
            if nodes.len() >= MAX_NODES {
                break;
            }
            best_g.insert(next_off, ng);
            let next_idx = nodes.len();
            nodes.push(Node {
                offset: next_off,
                parent: Some(idx),
                g: ng,
            });
            let h = manhattan(next_off, target);
            open.push(Reverse((ng + h, h, next_idx)));
        }
    }
    None
}

#[cfg(test)]
mod tests;
