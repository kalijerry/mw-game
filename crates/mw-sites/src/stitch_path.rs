//! 环路/捷径隧道的有界局部 3D A* 与曼哈顿折线寻路。
//!
//! 全程使用 `BTreeMap` 与 `BinaryHeap`（无未排序哈希），确保跨平台与跨线程确定性；
//! 除终点外严禁穿透已有房间的严格内腔。

use crate::socket::{Dir6, PlacedModule};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};

/// 局部 3D A* 单条隧道最大展开节点数。
const MAX_ASTAR_EXPANSIONS: usize = 256;

fn in_any_interior(p: [i16; 3], modules: &[PlacedModule]) -> bool {
    modules.iter().any(|m| {
        p[0] > m.bounds[0][0]
            && p[0] < m.bounds[1][0]
            && p[1] > m.bounds[0][1]
            && p[1] < m.bounds[1][1]
            && p[2] > m.bounds[0][2]
            && p[2] < m.bounds[1][2]
    })
}

/// 选取最靠近目标点 `toward` 的水平端口外侧 1 格作为隧道起/终点。
pub(crate) fn outside_exit(m: &PlacedModule, toward: [i16; 3]) -> [i16; 3] {
    let mut best = m.world_port(0);
    let mut best_d = i32::MAX;
    for i in 0..m.template.ports.len() {
        let (wp, dir) = m.world_port(i);
        if matches!(dir, Dir6::PosY | Dir6::NegY) {
            continue;
        }
        let d = (wp[0] as i32 - toward[0] as i32).abs()
            + (wp[1] as i32 - toward[1] as i32).abs()
            + (wp[2] as i32 - toward[2] as i32).abs();
        if d < best_d {
            best_d = d;
            best = (wp, dir);
        }
    }
    let n = best.1.normal();
    [best.0[0] + n[0], best.0[1] + n[1], best.0[2] + n[2]]
}

fn manhattan_polyline(start: [i16; 3], goal: [i16; 3], roof_y: i16) -> Vec<[i16; 3]> {
    let mut path = vec![start];
    let mut cur = start;
    let step_axis = |path: &mut Vec<[i16; 3]>, cur: &mut [i16; 3], axis: usize, target: i16| {
        let d = (target - cur[axis]).signum();
        while cur[axis] != target {
            cur[axis] += d;
            path.push(*cur);
        }
    };
    if (goal[1] - start[1]).abs() > 2 && start[0] != goal[0] && start[2] != goal[2] {
        let detour_y = roof_y.max(start[1]).max(goal[1]);
        step_axis(&mut path, &mut cur, 1, detour_y);
        step_axis(&mut path, &mut cur, 0, goal[0]);
        step_axis(&mut path, &mut cur, 2, goal[2]);
        step_axis(&mut path, &mut cur, 1, goal[1]);
    } else {
        step_axis(&mut path, &mut cur, 0, goal[0]);
        step_axis(&mut path, &mut cur, 2, goal[2]);
        step_axis(&mut path, &mut cur, 1, goal[1]);
    }
    path
}

/// 在预算内执行局部 3D A* 寻路，超预算时退化为绕外围高度的曼哈顿折线。
pub(crate) fn stitch_path(
    start: [i16; 3],
    goal: [i16; 3],
    modules: &[PlacedModule],
    roof_y: i16,
) -> Vec<[i16; 3]> {
    let h = |p: [i16; 3]| -> i32 {
        (p[0] as i32 - goal[0] as i32).abs()
            + (p[1] as i32 - goal[1] as i32).abs() * 2
            + (p[2] as i32 - goal[2] as i32).abs()
    };
    let mut heap = BinaryHeap::new();
    let mut g_score: BTreeMap<[i16; 3], i32> = BTreeMap::new();
    let mut came_from: BTreeMap<[i16; 3], [i16; 3]> = BTreeMap::new();
    g_score.insert(start, 0);
    heap.push(Reverse((h(start), 0i32, start)));
    let dirs = [
        [1i16, 0, 0],
        [-1, 0, 0],
        [0, 0, 1],
        [0, 0, -1],
        [0, 1, 0],
        [0, -1, 0],
    ];
    let mut expansions = 0usize;
    while let Some(Reverse((_, g, cur))) = heap.pop() {
        if cur == goal {
            let mut rev = vec![cur];
            let mut back = cur;
            while let Some(&prev) = came_from.get(&back) {
                rev.push(prev);
                back = prev;
            }
            rev.reverse();
            return rev;
        }
        expansions += 1;
        if expansions > MAX_ASTAR_EXPANSIONS {
            break;
        }
        if g > *g_score.get(&cur).unwrap_or(&i32::MAX) {
            continue;
        }
        for d in dirs {
            let nx = [cur[0] + d[0], cur[1] + d[1], cur[2] + d[2]];
            if nx != goal && in_any_interior(nx, modules) {
                continue;
            }
            let ng = g + if d[1] != 0 { 2 } else { 1 };
            if ng < *g_score.get(&nx).unwrap_or(&i32::MAX) {
                g_score.insert(nx, ng);
                came_from.insert(nx, cur);
                heap.push(Reverse((ng + h(nx), ng, nx)));
            }
        }
    }
    manhattan_polyline(start, goal, roof_y)
}

/// 将连续共线路径点合并为直段端点对 `(start, end)`。
pub(crate) fn merge_runs(path: &[[i16; 3]]) -> Vec<([i16; 3], [i16; 3])> {
    if path.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    let (mut s, mut prev, mut dir) = (path[0], path[0], [0i16; 3]);
    for &p in &path[1..] {
        let d = [p[0] - prev[0], p[1] - prev[1], p[2] - prev[2]];
        if dir == [0, 0, 0] {
            dir = d;
            prev = p;
        } else if d == dir {
            prev = p;
        } else {
            out.push((s, prev));
            s = prev;
            prev = p;
            dir = [p[0] - s[0], p[1] - s[1], p[2] - s[2]];
        }
    }
    out.push((s, prev));
    out
}
