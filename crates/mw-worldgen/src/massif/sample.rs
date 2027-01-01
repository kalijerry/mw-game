//! 在弯曲的局部格网上还原坡面与河槽，所有高度先按相对海面计算。

use super::relief::{blend, field, ramp, UNIT};
use super::{Column, Key, Plan, Recipe, Shape, CELLS, SIDE};
use mw_world::Coord;

const Q: i64 = UNIT;

struct Terrain {
    bed: Coord,
    lake: Option<Coord>,
    slope: Coord,
}

impl Plan {
    pub(super) fn grid(seed: i64, [x, z]: Key, size: Coord) -> Key {
        // 三级弯曲也作用于河道，保证山谷与水流重合。外缘衰减到零。
        let weight = ramp(x.abs().max(z.abs()) * 2048 / size, 1000, 855);
        let map = |v: Coord, salt: u32| {
            let large = field(seed, salt, x, z, size / 13);
            let small = field(seed, salt + 2, x, z, size / 49);
            let fine = field(seed, salt + 4, x, z, size / 173);
            let warp = (large * 5 / 4 + small / 3 + fine / 11) * weight / Q;
            let cell = v * CELLS as Coord * Q / size + CELLS as Coord * Q / 2;
            (cell + warp).clamp(0, CELLS as Coord * Q - 1)
        };
        [map(x, 12), map(z, 13)]
    }

    fn surface(&self, [x, z]: Key, r: Recipe) -> Terrain {
        let index = (z / Q) as usize * SIDE + (x / Q) as usize;
        let [a, b, c, d] = [index, index + 1, index + SIDE, index + SIDE + 1];
        let (u, v) = (x % Q, z % Q);
        let connected = |i: usize, j: usize| self.nodes[i].next == j || self.nodes[j].next == i;
        let diff = |i: usize, j: usize| self.nodes[i].bed.abs_diff(self.nodes[j].bed);
        // 沿汇水路径剖分四边形，否则选择较平缓的对角线，防止山脊截断斜向河道。
        let tri = if connected(a, d) || (!connected(b, c) && diff(a, d) <= diff(b, c)) {
            if u > v {
                [(a, Q - u), (b, u - v), (d, v)]
            } else {
                [(a, Q - v), (c, v - u), (d, u)]
            }
        } else if u + v < Q {
            [(a, Q - u - v), (b, u), (c, v)]
        } else {
            [(b, Q - v), (c, Q - u), (d, u + v - Q)]
        };
        let mut bed = 0;
        let mut lake = None;
        let (mut lo, mut hi) = (Coord::MAX, Coord::MIN);
        for (i, w) in tri {
            let n = &self.nodes[i];
            lo = lo.min(n.bed);
            hi = hi.max(n.bed);
            bed += w * n.bed;
            if n.spill > 0 && n.spill > n.bed && r.rain > 0 {
                lake = Some(n.spill);
            }
        }
        Terrain {
            bed: (bed + Q / 2).div_euclid(Q),
            lake,
            slope: (hi - lo) * CELLS as Coord * 100 / r.size,
        }
    }

    fn channels(&self, [x, z]: Key, r: Recipe) -> (i64, Coord) {
        // 每段只跨一格，影响半径小于半格，因此最多检查九个上游节点。
        let (cx, cz) = ((x + Q / 2) / Q, (z + Q / 2) / Q);
        if cx == 0 || cz == 0 || cx >= CELLS as i64 || cz >= CELLS as i64 {
            return (0, 0);
        }
        let mut strength = 0;
        let mut level = 0;
        let mut weights = 0;
        for j in cz - 1..=cz + 1 {
            for i in cx - 1..=cx + 1 {
                let n = &self.nodes[j as usize * SIDE + i as usize];
                if n.rain < 1000 || n.spill == 0 {
                    continue;
                }
                let dx = (n.next % SIDE) as i64 - i;
                let dz = (n.next / SIDE) as i64 - j;
                let (a, b) = (x - i * Q, z - j * Q);
                let t = ((dx * a + dz * b) / (dx * dx + dz * dz)).clamp(0, Q);
                let distance = (a - dx * t).pow(2) + (b - dz * t).pow(2);
                let width =
                    (25 + i64::from(n.rain.isqrt())).clamp(Q * 2 * CELLS as Coord / r.size, 240);
                let flow = ramp(distance, width * width * 4, 0);
                // 水面沿河心线下降。合流处按离各支流的距离平滑过渡。
                let w = flow * flow;
                weights += w;
                level += w * blend(n.spill, self.nodes[n.next].spill, t);
                strength = strength.max(flow);
            }
        }
        (strength, (level + weights / 2) / weights.max(1))
    }

    fn detail(&self, [x, z]: Key, r: Recipe, bed: Coord) -> Coord {
        let hills = field(self.seed, 18, x, z, r.spacing / 6);
        let rock = field(self.seed, 19, x, z, r.spacing / 19);
        let grit = field(self.seed, 20, x, z, 13);
        let relief = ramp(bed, 20, r.relief / 2);
        let mut grain = hills * 3 / 5 + rock / 4 + grit / 8;
        if r.shape == Shape::Karst {
            grain -= rock.abs() * i64::from(r.erosion) / 110;
        }
        grain * (3 + relief * r.relief / (Q * 14)) / Q
    }

    pub(super) fn sample(&self, local: Key, floor: Coord, sea: Coord, r: Recipe) -> Column {
        let absolute = |y| super::relief::absolute(sea, y);
        let mut out = Column {
            bed: absolute(floor),
            water: Some(sea),
            soil: 1,
            rock: false,
            snow: false,
            recipe: self.recipe,
            river: false,
            lake: false,
        };
        if local.iter().any(|v| v.abs() * 2 >= r.size) {
            return out;
        }
        let grid = Self::grid(self.seed, local, r.size);
        let terrain = self.surface(grid, r);
        let (flow, channel) = self.channels(grid, r);
        let mut bed = terrain.bed + self.detail(local, r, terrain.bed);
        let mut water = 0;
        if let Some(level) = terrain.lake {
            // 保留原有洼地深度，让湖岸绕过河谷细节，湖面只取最低溢流口。
            if terrain.bed < level {
                bed = bed.min(level - 1);
                water = level;
                out.lake = true;
            }
        }
        if flow > 0 {
            let depth = (2 + i64::from(r.rain) / 24) * ramp(flow, Q / 3, Q) / Q;
            let carved = blend(bed, channel - depth, ramp(flow, 0, Q / 3));
            if out.lake {
                bed = bed.min(carved);
            } else {
                bed = carved;
                if depth > 0 && channel > 0 {
                    water = channel;
                    out.river = true;
                }
            }
        }
        bed = bed.max(floor);
        out.bed = absolute(bed);
        out.water = (water > bed).then_some(water + sea);
        out.rock = bed > 10 && (terrain.slope > 62 || bed > r.relief * 3 / 4);
        out.snow = out.water.is_none() && bed >= r.snow_line;
        out.soil = if out.rock {
            0
        } else if out.water.is_some() {
            1
        } else if terrain.slope > 28 {
            2
        } else {
            4
        };
        out
    }
}
