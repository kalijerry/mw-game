//! 由海向内确定最低溢流路径，由分水岭向下汇集雨雪。刻蚀后重算一次流路。

use super::{Recipe, Shape, CELLS, SIDE};
use mw_world::Coord;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Debug)]
pub(super) struct Node {
    pub bed: Coord,
    pub spill: Coord,
    pub next: usize,
    pub rain: u32,
    pub grade: u16,
    pub bank: Coord,
    ice: u32,
}

fn route(nodes: &mut [Node], r: Recipe) {
    // 低于海面的内陆盆地也可能被山口围住，只有边界才是初始出水口。
    let mut front = BinaryHeap::new();
    for (i, n) in nodes.iter_mut().enumerate() {
        n.rain = r.rain;
        n.ice = if n.bed >= r.snow_line { 1 } else { 0 };
        if i % SIDE == 0 || i % SIDE == CELLS || i / SIDE == 0 || i / SIDE == CELLS {
            n.next = i;
            n.grade = 0;
            n.spill = 0;
            front.push(Reverse((0, i)));
        } else {
            n.next = usize::MAX;
        }
    }
    let mut order = Vec::with_capacity(nodes.len());
    // 相同的溢流高度按固定下标取舍。水只能流向先出队的节点，因此无环。
    while let Some(Reverse((level, i))) = front.pop() {
        if nodes[i].next == i {
            // 边界出口只访问格网内侧。
            let x = (i % SIDE).clamp(1, CELLS - 1);
            let z = (i / SIDE).clamp(1, CELLS - 1);
            visit(nodes, &mut front, i, z * SIDE + x, level);
            continue;
        }
        order.push(i);
        for row in [i - SIDE, i, i + SIDE] {
            for j in row - 1..=row + 1 {
                visit(nodes, &mut front, i, j, level);
            }
        }
    }
    for &i in order.iter().rev() {
        let j = nodes[i].next;
        nodes[j].rain += nodes[i].rain;
        nodes[j].ice += nodes[i].ice;
    }
}

fn visit(
    nodes: &mut [Node],
    front: &mut BinaryHeap<Reverse<(Coord, usize)>>,
    from: usize,
    to: usize,
    level: Coord,
) {
    let downstream = nodes[from].grade;
    let n = &mut nodes[to];
    if n.next == usize::MAX {
        n.spill = n.bed.max(level);
        // 同一溢流等高线内保留出水口方向。路径长度严格小于整张图的节点数。
        n.grade = if n.spill == level && level > 0 {
            downstream + 1
        } else {
            0
        };
        n.next = from;
        front.push(Reverse((n.spill, to)));
    }
}

fn erode(nodes: &mut [Node], r: Recipe) {
    let mut cuts = vec![0; nodes.len()];
    for (i, n) in nodes.iter().enumerate() {
        if n.bed <= 0 || n.next == i {
            continue;
        }
        // 汇水量决定冲刷能力，落差限制切深，海拔较低的平地只留浅沟。
        let descent = (n.spill - nodes[n.next].spill).max(0);
        let stream = i64::from(n.rain.saturating_sub(r.rain).isqrt());
        let cut = stream * (descent + 12).min(180) * i64::from(r.erosion) / 11500;
        cuts[i] = cuts[i].max(cut.min(n.bed / 3));
        if r.shape == Shape::Fjord && n.ice >= 4 {
            // 从雪线以上累积的冰舌向海推进，冰厚决定谷宽，中央深槽可被海水淹没。
            let weight = i64::from(n.ice.isqrt()).min(10) * i64::from(r.erosion);
            let depth = (r.relief + 180) * weight / 1600;
            let trough = depth.min(n.bed + 64);
            cuts[i] = cuts[i].max(trough);
            for j in [i - 1, i + 1, i - SIDE, i + SIDE] {
                cuts[j] = cuts[j].max(trough * 2 / 5);
            }
        }
    }
    for (n, cut) in nodes.iter_mut().zip(cuts) {
        n.bed -= cut;
    }
}

pub(super) fn plan(heights: Vec<Coord>, r: Recipe) -> Vec<Node> {
    let mut nodes: Vec<_> = heights
        .into_iter()
        .map(|bed| Node {
            bed,
            spill: 0,
            next: 0,
            rain: 0,
            grade: 0,
            bank: 0,
            ice: 0,
        })
        .collect();
    route(&mut nodes, r);
    if r.erosion != 0 {
        erode(&mut nodes, r);
        route(&mut nodes, r);
    }
    // 岸格也可能落在湖盆隔壁不含湿顶点的三角形中。把岸线参考水位扩到一圈陆地，
    // 只供细节衰减使用，绝不把这层参考水位写成实体水或额外的土堤。
    if r.rain > 0 {
        for i in 0..nodes.len() {
            let level = nodes[i].spill;
            if level <= 0 || nodes[i].bed >= level {
                continue;
            }
            for row in [i - SIDE, i, i + SIDE] {
                for n in &mut nodes[row - 1..=row + 1] {
                    if n.bed >= level {
                        n.bank = n.bank.max(level);
                    }
                }
            }
        }
    }
    nodes
}
