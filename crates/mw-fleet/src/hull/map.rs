//! 干格子的增量版本：方块变了只重算受影响的那一片，不随整船大小走。
//!
//! 每个挡不住水的格子记一个“水位”：从包围盒外面走到它，路上最高点最低是多少。
//! 水位高于自己就是干的（走不到的记作无穷高），定义与 [`super::dry_cells`] 一致。
//! 每格再记水是从哪个邻格来的：放上挡水方块时只作废顺着它传下去的那些格子，再从
//! 周围补回来；拆掉时只把水位降下来的部分往外推。
use crate::ground::cell;
use crate::Catalog;
use mw_space_store::Space;
use mw_vehicle::{Cell, DIRS};
use mw_world::BlockPos;
use std::collections::VecDeque;

type At = [i32; 3];

/// 有方块。
const SOLID: u8 = 1;
/// 挡水。
const WALL: u8 = 2;
/// 水从数组外面直接来。
const SOURCE: u8 = 6;
const NOBODY: u8 = 7;
const NEVER: i32 = i32::MAX;
/// 包围盒外留几圈空格：往外扩建几格不用整个重铺。
const PAD: i32 = 4;
/// 一次改的格子多过这个数（联机分段收大船时），整个重铺比逐格补快。
const BULK: usize = 4096;

/// 一艘船的干格子，跟着方块变化增量维护。
#[derive(Default)]
pub struct DryMap {
    lo: At,
    size: [usize; 3],
    kind: Vec<u8>,
    level: Vec<i32>,
    from: Vec<u8>,
    dry: Vec<bool>,
}

fn kind_of(c: Option<Cell>) -> u8 {
    c.map_or(0, |c| {
        SOLID | if c.solid && c.watertight { WALL } else { 0 }
    })
}

impl DryMap {
    /// 整船算一遍。
    #[must_use]
    pub fn new(space: &Space, catalog: &Catalog) -> Self {
        let solid: Vec<(At, u8)> = space
            .cells()
            .into_iter()
            .map(|(p, block)| (cell(p), kind_of(catalog.cell(block))))
            .filter(|&(_, k)| k != 0)
            .collect();
        let Some(&(first, _)) = solid.first() else {
            return Self::default();
        };
        let (lo, hi) = solid.iter().fold((first, first), |(lo, hi), (c, _)| {
            (
                std::array::from_fn(|i| lo[i].min(c[i])),
                std::array::from_fn(|i| hi[i].max(c[i])),
            )
        });
        let size = std::array::from_fn(|i| (hi[i] - lo[i] + 1 + 2 * PAD) as usize);
        let len = size.iter().product();
        let mut map = Self {
            lo: lo.map(|v| v - PAD),
            size,
            kind: vec![0; len],
            level: vec![NEVER; len],
            from: vec![NOBODY; len],
            dry: vec![false; len],
        };
        for (c, k) in solid {
            let i = map.slot(c);
            map.kind[i] = k;
        }
        let mut queue = map.queue();
        // 数组最外一圈都是空的，水从外面直接进来。
        for i in 0..len {
            let c = map.at(i);
            let edge =
                (0..3).any(|k| c[k] == map.lo[k] || c[k] == map.lo[k] + map.size[k] as i32 - 1);
            if edge {
                (map.level[i], map.from[i]) = (c[1], SOURCE);
                queue[(c[1] - map.lo[1]) as usize].push_back(i);
            }
        }
        map.spread(queue, &mut Vec::new());
        for i in 0..len {
            map.dry[i] = map.is_dry(i);
        }
        map
    }

    /// `changed` 是上次以来动过的格子。返回干格子有没有变。
    pub fn update(&mut self, space: &Space, catalog: &Catalog, changed: &[BlockPos]) -> bool {
        if changed.len() > BULK {
            return self.rebuild(space, catalog);
        }
        let mut touched = Vec::new();
        let (mut shut, mut opened) = (Vec::new(), Vec::new());
        for &p in changed {
            let (c, k) = (cell(p), kind_of(catalog.cell(space.get(p))));
            // 方块要离数组的边至少一格，否则整个重铺。
            let inner =
                (0..3).all(|i| c[i] > self.lo[i] && c[i] < self.lo[i] + self.size[i] as i32 - 1);
            if !inner {
                if k == 0 {
                    continue;
                }
                return self.rebuild(space, catalog);
            }
            let i = self.slot(c);
            let old = std::mem::replace(&mut self.kind[i], k);
            if old == k {
                continue;
            }
            touched.push(i);
            match (old & WALL != 0, k & WALL != 0) {
                (false, true) => shut.push(i),
                (true, false) => opened.push(i),
                _ => {}
            }
        }
        // 先作废顺着新墙传下去的水位，再从还有效的邻格和数组外补回来。
        let mut lost = Vec::new();
        let mut todo = shut;
        for &i in &todo {
            (self.level[i], self.from[i]) = (NEVER, NOBODY);
        }
        while let Some(i) = todo.pop() {
            for (d, n) in self.near(i) {
                // `d` 是从 i 到 n，反过来的朝向成对挨着。
                if self.from[n] == (d ^ 1) {
                    (self.level[n], self.from[n]) = (NEVER, NOBODY);
                    todo.push(n);
                    lost.push(n);
                }
            }
        }
        let mut queue = self.queue();
        for &i in lost.iter().chain(&opened) {
            if self.kind[i] & WALL != 0 {
                continue;
            }
            let y = self.at(i)[1];
            for (d, n) in self.near(i) {
                let level = self.level[n].max(y);
                if self.kind[n] & WALL == 0 && level < self.level[i] {
                    (self.level[i], self.from[i]) = (level, d);
                }
            }
            if self.level[i] != NEVER {
                queue[(self.level[i] - self.lo[1]) as usize].push_back(i);
            }
        }
        touched.extend(lost);
        self.spread(queue, &mut touched);
        self.refresh(&touched)
    }

    fn rebuild(&mut self, space: &Space, catalog: &Catalog) -> bool {
        let old = std::mem::replace(self, Self::new(space, catalog));
        old.cells() != self.cells()
    }

    /// 现在的干格子，载具自己的坐标，升序。
    #[must_use]
    pub fn cells(&self) -> Vec<At> {
        let dry = self.dry.iter().enumerate().filter(|(_, d)| **d);
        dry.map(|(i, _)| self.at(i)).collect()
    }

    fn queue(&self) -> Vec<VecDeque<usize>> {
        vec![VecDeque::new(); self.size[1]]
    }

    /// 水位从低到高往外推，只改会变低的格子。
    fn spread(&mut self, mut queue: Vec<VecDeque<usize>>, changed: &mut Vec<usize>) {
        for low in 0..queue.len() {
            while let Some(i) = queue[low].pop_front() {
                if self.level[i] != self.lo[1] + low as i32 {
                    continue;
                }
                for (d, n) in self.near(i) {
                    if self.kind[n] & WALL != 0 {
                        continue;
                    }
                    let level = self.level[i].max(self.at(n)[1]);
                    if level < self.level[n] {
                        (self.level[n], self.from[n]) = (level, d ^ 1);
                        changed.push(n);
                        queue[(level - self.lo[1]) as usize].push_back(n);
                    }
                }
            }
        }
    }

    /// 重新判定这些格子和它们的邻格。
    fn refresh(&mut self, touched: &[usize]) -> bool {
        let mut any = false;
        for &i in touched {
            let near = self.near(i).map(|(_, n)| n);
            for k in std::iter::once(i).chain(near) {
                let dry = self.is_dry(k);
                any |= std::mem::replace(&mut self.dry[k], dry) != dry;
            }
        }
        any
    }

    /// 挡不住水、水又灌不到。
    fn hollow(&self, i: usize) -> bool {
        self.kind[i] & WALL == 0 && self.level[i] > self.at(i)[1]
    }

    /// 灌不到的格子，加上被它们和船壳围住的机器。
    fn is_dry(&self, i: usize) -> bool {
        if self.hollow(i) {
            return true;
        }
        if self.kind[i] & SOLID == 0 {
            return false;
        }
        let mut any = false;
        for (_, n) in self.near(i) {
            if self.hollow(n) {
                any = true;
            } else if self.kind[n] & SOLID == 0 {
                return false;
            }
        }
        any
    }

    /// 数组里挨着的格子，带上朝向在 [`DIRS`] 里的序号。
    fn near(&self, i: usize) -> impl Iterator<Item = (u8, usize)> + use<> {
        let (c, lo, size) = (self.at(i), self.lo, self.size);
        let [_, y, z] = size.map(|v| v as isize);
        DIRS.into_iter().enumerate().filter_map(move |(d, step)| {
            let inside = (0..3).all(|k| ((c[k] + step[k] - lo[k]) as u32 as usize) < size[k]);
            let stride = (step[0] as isize * y + step[1] as isize) * z + step[2] as isize;
            inside.then(|| (d as u8, i.wrapping_add_signed(stride)))
        })
    }

    fn slot(&self, c: At) -> usize {
        let v: [usize; 3] = std::array::from_fn(|i| (c[i] - self.lo[i]) as usize);
        (v[0] * self.size[1] + v[1]) * self.size[2] + v[2]
    }

    fn at(&self, i: usize) -> At {
        let (r, z) = (i / self.size[2], i % self.size[2]);
        let v = [r / self.size[1], r % self.size[1], z];
        std::array::from_fn(|k| v[k] as i32 + self.lo[k])
    }
}
