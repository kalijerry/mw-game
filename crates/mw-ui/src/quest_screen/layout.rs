//! 按前置关系自动排版一章的任务图：主节点居中，分支向四周散开。
//!
//! 先从连线里挑出一棵生成树（优先连最深的前置），以树的中心为圆心按层向外摆，
//! 子树越大分到的角度越宽；最后把挨得太近的节点推开。同样的输入得到同样的结果。

use std::collections::{HashSet, VecDeque};
use std::f32::consts::{PI, TAU};

/// 节点的分量，决定大小和形状。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    /// 本章的中心节点。
    Core,
    /// 分叉或汇合处。
    Hub,
    /// 其余节点。
    #[default]
    Leaf,
}

/// 一章的排版结果，下标都是章内序号。
#[derive(Debug, Default)]
pub(crate) struct Placed {
    /// 位置，单位是一格。
    pub(crate) pos: Vec<(f32, f32)>,
    pub(crate) kind: Vec<Kind>,
    /// 生成树上的连线 `(前置, 后续)`。
    pub(crate) tree: HashSet<(usize, usize)>,
}

/// 同一层和相邻层之间至少隔开的格数。
const RING: f32 = 1.15;
/// 任意两个节点中心的最小距离。
const GAP: f32 = 1.05;
/// 画布是横的，左右多摊开一些。
const WIDE: f32 = 1.3;

fn root(up: &mut [usize], mut x: usize) -> usize {
    while up[x] != x {
        up[x] = up[up[x]];
        x = up[x];
    }
    x
}

/// 从 `start` 出发的访问顺序和各点层数；到不了的点层数为 `usize::MAX`。
fn walk(adj: &[Vec<usize>], start: usize) -> (Vec<usize>, Vec<usize>) {
    let mut depth = vec![usize::MAX; adj.len()];
    let mut order = Vec::new();
    let mut queue = VecDeque::from([start]);
    depth[start] = 0;
    while let Some(x) = queue.pop_front() {
        order.push(x);
        for &y in &adj[x] {
            if depth[y] == usize::MAX {
                depth[y] = depth[x] + 1;
                queue.push_back(y);
            }
        }
    }
    (order, depth)
}

/// 每个节点最长前置链的长度。书里可能有环，按轮数收住。
fn ranks(parents: &[Vec<usize>]) -> Vec<usize> {
    let mut rank = vec![0; parents.len()];
    for _ in 0..parents.len() {
        let mut changed = false;
        for (i, ps) in parents.iter().enumerate() {
            let want = ps.iter().map(|&p| rank[p] + 1).max().unwrap_or(0);
            if want > rank[i] && want <= parents.len() {
                rank[i] = want;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    rank
}

/// 生成树：先连每个节点最深的前置，再用其余连线把没连上的块接起来。
fn spanning(parents: &[Vec<usize>]) -> (Vec<Vec<usize>>, HashSet<(usize, usize)>) {
    let rank = ranks(parents);
    let mut edges = Vec::new();
    for (i, ps) in parents.iter().enumerate() {
        let main = ps
            .iter()
            .copied()
            .max_by_key(|&p| (rank[p], usize::MAX - p));
        for &p in ps {
            let span = rank[i].abs_diff(rank[p]);
            edges.push((usize::from(main != Some(p)), span, p, i));
        }
    }
    edges.sort_unstable();
    let mut up: Vec<usize> = (0..parents.len()).collect();
    let mut adj = vec![Vec::new(); parents.len()];
    let mut tree = HashSet::new();
    for (_, _, p, i) in edges {
        let (a, b) = (root(&mut up, p), root(&mut up, i));
        if a != b {
            up[a] = b;
            adj[p].push(i);
            adj[i].push(p);
            tree.insert((p, i));
        }
    }
    (adj, tree)
}

/// 离最远节点最近的那个，同样远时挑连线多的。
fn centre(adj: &[Vec<usize>], nodes: &[usize]) -> usize {
    let far = |i: usize| {
        let (order, depth) = walk(adj, i);
        order.last().map_or(0, |&x| depth[x])
    };
    nodes
        .iter()
        .copied()
        .min_by_key(|&i| (far(i), usize::MAX - adj[i].len(), i))
        .unwrap_or(0)
}

/// 把互不相连的块挂到最大那块的中心上，返回全图中心。
fn join(adj: &mut [Vec<usize>]) -> usize {
    let mut seen = vec![false; adj.len()];
    let mut parts = Vec::new();
    for i in 0..adj.len() {
        if !seen[i] {
            let part = walk(adj, i).0;
            part.iter().for_each(|&x| seen[x] = true);
            parts.push(part);
        }
    }
    parts.sort_by_key(|p| usize::MAX - p.len());
    let core = centre(adj, &parts[0]);
    for part in &parts[1..] {
        let head = part.iter().copied().max_by_key(|&i| adj[i].len());
        if let Some(head) = head {
            adj[core].push(head);
            adj[head].push(core);
        }
    }
    core
}

/// 按层向外摆。
fn radial(adj: &[Vec<usize>], core: usize) -> Vec<(f32, f32)> {
    let n = adj.len();
    let (order, depth) = walk(adj, core);
    let level = &depth;
    let kids = |x: usize| adj[x].iter().copied().filter(move |&y| level[y] > level[x]);
    let mut weight = vec![1.0f32; n];
    for &x in order.iter().rev() {
        let sum: f32 = kids(x).map(|y| weight[y]).sum();
        weight[x] = sum.max(1.0);
    }
    let mut angle = vec![0.0f32; n];
    let mut span = vec![(-PI, PI); n];
    for &x in &order {
        let mut next: Vec<usize> = kids(x).collect();
        next.sort_by(|&a, &b| weight[b].total_cmp(&weight[a]).then(a.cmp(&b)));
        if x == core {
            // 大支和小支交错摆，免得挤在一侧。
            let even = next.iter().step_by(2).copied();
            let odd = next.iter().skip(1).step_by(2).rev().copied();
            next = even.chain(odd).collect();
        }
        let total: f32 = next.iter().map(|&y| weight[y]).sum();
        let (from, to) = span[x];
        let mut at = from;
        for y in next {
            let share = (to - from) * weight[y] / total;
            // 离开中心后，一支最多张开约九十度。
            let used = if x == core { share } else { share.min(1.6) };
            span[y] = (at, at + used);
            angle[y] = at + used / 2.0;
            at += share;
        }
    }
    let deepest = order.last().map_or(0, |&x| depth[x]);
    let mut radius = vec![0.0f32; deepest + 1];
    for k in 1..=deepest {
        let mut ring: Vec<f32> = order
            .iter()
            .filter(|&&x| depth[x] == k)
            .map(|&x| angle[x])
            .collect();
        ring.sort_by(f32::total_cmp);
        let inner = radius[k - 1];
        let mut r = inner + if k == 1 { 1.45 } else { RING };
        if ring.len() > 1 {
            let narrow = (0..ring.len())
                .map(|i| (ring[(i + 1) % ring.len()] - ring[i]).rem_euclid(TAU))
                .fold(TAU, f32::min);
            r = r.max((RING / narrow.max(1e-3)).min(inner + 3.0));
        }
        radius[k] = r;
    }
    (0..n)
        .map(|x| {
            let a = angle[x] - PI / 2.0 + 0.35;
            let r = radius[depth[x]];
            (a.cos() * r * WIDE, a.sin() * r)
        })
        .collect()
}

/// 把挨得太近的节点推开，中心不动。
fn spread(pos: &mut [(f32, f32)], core: usize) {
    for _ in 0..200 {
        let mut moved = false;
        for a in 0..pos.len() {
            for b in a + 1..pos.len() {
                let (dx, dy) = (pos[b].0 - pos[a].0, pos[b].1 - pos[a].1);
                let len = dx.hypot(dy);
                if len >= GAP {
                    continue;
                }
                moved = true;
                let (ux, uy) = if len > 1e-4 {
                    (dx / len, dy / len)
                } else {
                    (1.0, 0.0)
                };
                let step = (GAP - len) / 2.0 + 0.01;
                if a != core {
                    pos[a] = (pos[a].0 - ux * step, pos[a].1 - uy * step);
                }
                if b != core {
                    pos[b] = (pos[b].0 + ux * step, pos[b].1 + uy * step);
                }
            }
        }
        if !moved {
            break;
        }
    }
}

/// `parents[i]` 是章内第 `i` 个任务的本章前置。
pub(crate) fn place(parents: &[Vec<usize>]) -> Placed {
    let n = parents.len();
    if n == 0 {
        return Placed::default();
    }
    let (mut adj, tree) = spanning(parents);
    let mut links = vec![0usize; n];
    for (i, ps) in parents.iter().enumerate() {
        links[i] += ps.len();
        ps.iter().for_each(|&p| links[p] += 1);
    }
    let core = join(&mut adj);
    let mut pos = radial(&adj, core);
    spread(&mut pos, core);
    let kind = (0..n)
        .map(|i| match i {
            _ if i == core => Kind::Core,
            _ if links[i] >= 3 => Kind::Hub,
            _ => Kind::Leaf,
        })
        .collect();
    Placed { pos, kind, tree }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apart(p: &Placed) -> f32 {
        let mut least = f32::MAX;
        for (a, x) in p.pos.iter().enumerate() {
            for y in &p.pos[a + 1..] {
                least = least.min((x.0 - y.0).hypot(x.1 - y.1));
            }
        }
        least
    }

    #[test]
    fn a_wide_fan_spreads_around_the_hub() {
        let mut parents = vec![Vec::new()];
        parents.extend((0..11).map(|_| vec![0]));
        let p = place(&parents);
        assert_eq!(p.kind[0], Kind::Core);
        assert!(apart(&p) >= GAP - 0.05);
        let right = p.pos[1..].iter().filter(|q| q.0 > p.pos[0].0).count();
        assert!((3..=8).contains(&right), "两侧都有：{right}");
    }

    #[test]
    fn loose_quests_and_cycles_still_get_a_place() {
        let p = place(&[vec![1], vec![0], Vec::new(), vec![2]]);
        assert_eq!(p.pos.len(), 4);
        assert!(apart(&p) >= GAP - 0.05);
        assert!(place(&[]).pos.is_empty());
    }
}
