//! 从 `path` 拆出：`steps`、`route`。

use super::*;

impl Map<'_> {
    pub(super) fn steps(&self, p: BlockPos, out: &mut Vec<(Step, f32)>) {
        let up = |q: BlockPos, n: i32| q.offset([0, n, 0]);
        let walk = |to: BlockPos| Step { to, fill: None };
        for d in [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
            let n = p.offset(d);
            let Some(mut head) = self.clear(up(n, 1)) else {
                continue;
            };
            if self.cell(up(n, 1)) == Cell::Water {
                head += 6.0;
            }
            if let Some(feet) = self.clear(n) {
                if self.holds(n) {
                    out.push((walk(n), PACE + head + feet));
                } else {
                    for k in 1..=3 {
                        let q = up(n, -k);
                        if self.cell(q) != Cell::Open && self.cell(q) != Cell::Water {
                            break;
                        }
                        if self.holds(q) {
                            out.push((walk(q), PACE + 0.15 * k as f32 + head + feet));
                            break;
                        }
                    }
                    if self.filler > 0 && self.solid(up(p, -1)) {
                        out.push((
                            Step {
                                to: n,
                                fill: Some(up(n, -1)),
                            },
                            2.5 + head + feet,
                        ));
                    }
                }
            }
            if self.solid(n) && self.holds(p) {
                if let (Some(a), Some(b)) = (self.clear(up(p, 2)), self.clear(up(n, 2))) {
                    out.push((walk(up(n, 1)), 0.45 + a + b + head));
                }
            }
        }
        let below = up(p, -1);
        if let Some(c) = self.clear(below) {
            // 不往水底扎，免得憋死。
            let dive = self.cell(p) == Cell::Water && self.cell(below) == Cell::Water;
            if !dive && (self.solid(up(p, -2)) || self.cell(below) == Cell::Water) {
                out.push((walk(below), 0.4 + c));
            }
        }
        if let Some(c) = self.clear(up(p, 2)) {
            if self.cell(p) == Cell::Water {
                // 人浮不出水面，只在水里往上游。
                if self.cell(up(p, 1)) == Cell::Water {
                    out.push((walk(up(p, 1)), 0.5 + c));
                }
            } else if self.filler > 0 && self.solid(below) && !self.bot.is_usable(below) {
                out.push((
                    Step {
                        to: up(p, 1),
                        fill: Some(p),
                    },
                    1.5 + c,
                ));
            }
        }
    }
}

impl Bot {
    /// 搜一条路；够不着时给一条通到最近处的路，一步都走不了为 `None`。
    pub(crate) fn route(
        &self,
        aim: Vec3,
        there: &dyn Fn(&Bot, BlockPos) -> bool,
    ) -> Option<Vec<Step>> {
        let map = Map {
            bot: self,
            cost: Default::default(),
            filler: FILLER.iter().map(|k| self.free(k)).sum(),
        };
        let start = self.cell();
        let guess = |p: BlockPos| (mid(p) - aim).length() * PACE * HASTE;
        let mut best: Trail = HashMap::from([(key(start), (0.0, None))]);
        let mut open = BinaryHeap::from([(Reverse((guess(start) * 1000.0) as u32), key(start))]);
        let mut done = std::collections::HashSet::new();
        let mut near = (f32::INFINITY, key(start));
        // 徒手挖石头很慢，按上面那笔账会觉得原地最好；那时只看谁离得近。
        let mut close = near;
        let mut next = Vec::new();
        let mut end = None;
        while let Some((_, k)) = open.pop() {
            if !done.insert(k) {
                continue;
            }
            let p = BlockPos::new(k.0, k.1, k.2);
            if there(self, p) {
                end = Some(k);
                break;
            }
            let g = best[&k].0;
            if guess(p) + g * 0.05 < near.0 {
                near = (guess(p) + g * 0.05, k);
            }
            if guess(p) < close.0 {
                close = (guess(p), k);
            }
            if done.len() > MOST_NODES {
                break;
            }
            next.clear();
            map.steps(p, &mut next);
            for (s, c) in &next {
                let sore = self.sore.get(&[s.to.x, s.to.y, s.to.z]).copied();
                let (q, g) = (key(s.to), g + c + 6.0 * sore.unwrap_or(0) as f32);
                if s.fill.is_none() && map.undermined(&best, k, s.to) {
                    continue;
                }
                if best.get(&q).is_none_or(|b| g < b.0) {
                    best.insert(q, (g, Some((k, *s))));
                    open.push((Reverse(((g + guess(s.to)) * 1000.0) as u32), q));
                }
            }
        }
        // 太远或还没载入：先走到搜到的最近处，到了再搜。
        let part = if near.1 == key(start) { close } else { near };
        let mut at = end.unwrap_or(part.1);
        let mut path = Vec::new();
        while let Some((from, s)) = best[&at].1 {
            path.push(s);
            at = from;
        }
        path.reverse();
        (!path.is_empty()).then_some(path)
    }
}
