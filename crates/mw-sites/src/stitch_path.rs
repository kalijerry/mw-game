//! 环路/捷径隧道的有界局部 3D A* 与外围绕行寻路。
//!
//! 全程使用 `BTreeMap` 与 `BinaryHeap`（无未排序哈希），确保跨平台与跨线程确定性；
//! 无论 A* 命中还是外围绕行兜底，均严禁穿透任何房间的严格内腔。

use crate::socket::{Dir6, PlacedModule};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, VecDeque};

/// 局部 3D A* 单条隧道最大展开节点数。
const MAX_ASTAR_EXPANSIONS: usize = 384;

const DIRS6: [[i16; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
    [0, 1, 0],
    [0, -1, 0],
];

/// 判断坐标是否严格位于任意房间模块内腔（不含外壁）。
pub(crate) fn in_any_interior(p: [i16; 3], modules: &[PlacedModule]) -> bool {
    modules.iter().any(|m| {
        p[0] > m.bounds[0][0]
            && p[0] < m.bounds[1][0]
            && p[1] > m.bounds[0][1]
            && p[1] < m.bounds[1][1]
            && p[2] > m.bounds[0][2]
            && p[2] < m.bounds[1][2]
    })
}

/// 选取最靠近目标点 `toward` 的水平端口，返回 `(端口壁面坐标, 外侧 1 格坐标)`。
pub(crate) fn outside_exit(m: &PlacedModule, toward: [i16; 3]) -> ([i16; 3], [i16; 3]) {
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
    (
        best.0,
        [best.0[0] + n[0], best.0[1] + n[1], best.0[2] + n[2]],
    )
}

fn on_shell(p: [i16; 3], shell: [[i16; 3]; 2]) -> bool {
    p[0] <= shell[0][0]
        || p[0] >= shell[1][0]
        || p[1] <= shell[0][1]
        || p[1] >= shell[1][1]
        || p[2] <= shell[0][2]
        || p[2] >= shell[1][2]
}

fn step_line(path: &mut Vec<[i16; 3]>, cur: &mut [i16; 3], axis: usize, target: i16) {
    let d = (target - cur[axis]).signum();
    while cur[axis] != target {
        cur[axis] += d;
        path.push(*cur);
    }
}

/// 从 `start` 沿非内腔体素逃逸至全局外包壳 `shell`，返回从 `start` 到壳面点的路径。
fn escape_to_shell(
    start: [i16; 3],
    modules: &[PlacedModule],
    shell: [[i16; 3]; 2],
) -> Vec<[i16; 3]> {
    if on_shell(start, shell) {
        return vec![start];
    }
    let mut seen: BTreeMap<[i16; 3], [i16; 3]> = BTreeMap::new();
    let mut q = VecDeque::new();
    seen.insert(start, start);
    q.push_back(start);
    while let Some(cur) = q.pop_front() {
        if on_shell(cur, shell) {
            let mut rev = vec![cur];
            let mut back = cur;
            while back != start {
                let prev = seen[&back];
                rev.push(prev);
                back = prev;
            }
            rev.reverse();
            return rev;
        }
        for d in DIRS6 {
            let nx = [cur[0] + d[0], cur[1] + d[1], cur[2] + d[2]];
            if nx[0] < shell[0][0]
                || nx[0] > shell[1][0]
                || nx[1] < shell[0][1]
                || nx[1] > shell[1][1]
                || nx[2] < shell[0][2]
                || nx[2] > shell[1][2]
            {
                continue;
            }
            if !seen.contains_key(&nx) && !in_any_interior(nx, modules) {
                seen.insert(nx, cur);
                q.push_back(nx);
            }
        }
    }
    // 理论不可达：各房间间距 ≥ 2 格。保留单点防止 panic。
    vec![start]
}

fn outer_shell_route(
    start: [i16; 3],
    goal: [i16; 3],
    modules: &[PlacedModule],
    shell: [[i16; 3]; 2],
) -> Vec<[i16; 3]> {
    let mut p_start = escape_to_shell(start, modules, shell);
    let mut p_goal = escape_to_shell(goal, modules, shell);
    let s_end = *p_start.last().unwrap();
    let g_end = *p_goal.last().unwrap();

    // 在严格外包壳面上绕行（绝不进入任何房间内腔）：
    // 先沿当前壳面走到顶面 `y = shell[1][1]`，再走 X/Z，再沿目标壳面回到 `g_end`。
    let mut mid = Vec::new();
    let mut cur = s_end;
    let push_face = |mid: &mut Vec<[i16; 3]>, cur: &mut [i16; 3], target: [i16; 3]| {
        step_line(mid, cur, 0, target[0]);
        step_line(mid, cur, 2, target[2]);
        step_line(mid, cur, 1, target[1]);
    };
    if s_end[1] < shell[1][1] {
        // 先确保在 X 或 Z 外壳面上再抬升到顶面。
        if s_end[0] != shell[0][0]
            && s_end[0] != shell[1][0]
            && s_end[2] != shell[0][2]
            && s_end[2] != shell[1][2]
        {
            step_line(&mut mid, &mut cur, 0, shell[1][0]);
        }
        step_line(&mut mid, &mut cur, 1, shell[1][1]);
    }
    if g_end[1] < shell[1][1] {
        let mut g_top = g_end;
        if g_top[0] != shell[0][0]
            && g_top[0] != shell[1][0]
            && g_top[2] != shell[0][2]
            && g_top[2] != shell[1][2]
        {
            g_top[0] = shell[1][0];
        }
        g_top[1] = shell[1][1];
        push_face(&mut mid, &mut cur, [g_top[0], shell[1][1], g_top[2]]);
        step_line(&mut mid, &mut cur, 1, g_end[1]);
        step_line(&mut mid, &mut cur, 0, g_end[0]);
    } else {
        push_face(&mut mid, &mut cur, g_end);
    }

    p_start.extend(mid);
    p_goal.reverse();
    p_start.extend(p_goal.into_iter().skip(1));
    p_start
}

/// 在预算内执行局部 3D A* 寻路，超预算时沿外包壳严格避让房间内腔绕行。
pub(crate) fn stitch_path(
    start: [i16; 3],
    goal: [i16; 3],
    modules: &[PlacedModule],
    shell: [[i16; 3]; 2],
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
        for d in DIRS6 {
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
    outer_shell_route(start, goal, modules, shell)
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
