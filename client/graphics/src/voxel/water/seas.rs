//! 水面有多像大海：浪有多大，水有多清。大海清，河湖浑。
//!
//! 水有多清只看地点：四周一百来格里露天的水面占几成。大海中间全是水，河湖两边都是岸，
//! 岸边到外海慢慢变清。不看视距，也不记从前见过什么，同一处水任何时候看都一样。
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

/// 往四面各看这么多个区块。
const AROUND: usize = 3;
/// 水面占到这么多开始像海，到后一个数完全是海。六十格宽的河约占一半，还算河。
const SHARE: [f32; 2] = [0.55, 0.75];
/// 给着色器的一张方图，每格一个区块列，相机在正中。与 `water_planar.wgsl` 的 `SEA_MAP` 相同。
pub(super) const EDGE: usize = 64;
/// 每格要看两边各 AROUND 列。
pub(super) const SPAN: usize = 2 * AROUND + 1;
pub(super) const WIDE: usize = EDGE + 2 * AROUND;
/// 最小的水塘波纹有多大，着色器里没列出高度的水也用它（`water_planar.wgsl` 里有同一个数）。
pub(super) const STILL: f32 = 0.3;

/// 总面积 `area` 格的水面，波纹是大海的几分之几：风吹过的水面越长，浪越大。
pub(super) fn liveliness(area: f32) -> f32 {
    let t = ((area.max(1.) / 1500.).log2() / (60000f32 / 1500.).log2()).clamp(0., 1.);
    STILL + (1. - STILL) * t * t * (3. - 2. * t)
}

/// 各种水色分别有多少，按编号。
pub(super) type Tones = [f32; 4];

/// 一列区块：加载了几个，露天的水面有多少格，各种水色有多少。
#[derive(Clone, Copy, Default)]
struct Column {
    chunks: u32,
    open: f32,
    tones: Tones,
}

/// 已加载的各列区块里有多少露天的水。
#[derive(Default)]
pub(super) struct Open {
    columns: HashMap<[i32; 2], Column>,
    /// 每改一次加一，图据此知道要不要重算。
    changes: u64,
}

impl Open {
    /// 加载了区块 `key`，里面有 `open` 格露天的水。
    pub fn add(&mut self, key: [i32; 3], (open, tones): (f32, Tones)) {
        let column = self.columns.entry([key[0], key[2]]).or_default();
        column.chunks += 1;
        column.open += open;
        (0..4).for_each(|k| column.tones[k] += tones[k]);
        self.changes += 1;
    }

    /// 换渲染原点：列坐标减去 `by`；超出本地 `i32` 范围的列丢弃。
    pub fn shift(&mut self, [x, z]: [i64; 2]) {
        self.columns = std::mem::take(&mut self.columns)
            .into_iter()
            .filter_map(|([a, b], c)| {
                let na = i32::try_from(i64::from(a).checked_sub(x)?).ok()?;
                let nb = i32::try_from(i64::from(b).checked_sub(z)?).ok()?;
                Some(([na, nb], c))
            })
            .collect();
        self.changes += 1;
    }

    /// 卸下区块 `key`，数目要与加载时相同。
    pub fn remove(&mut self, key: [i32; 3], (open, tones): (f32, Tones)) {
        let place = [key[0], key[2]];
        if let Some(column) = self.columns.get_mut(&place) {
            column.chunks -= 1;
            column.open -= open;
            (0..4).for_each(|k| column.tones[k] -= tones[k]);
            if column.chunks == 0 {
                self.columns.remove(&place);
            }
            self.changes += 1;
        }
    }
}

/// 布局与着色器里的 `Seas` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SeaMap {
    /// 图的左上角是哪一列区块；第三项是远海的水面高度，由 `planar` 填。
    pub corner: [f32; 4],
    /// 每列有几成像海，再是第 1 到 3 种水色各占几成，都是 0 到 255。先横后竖。
    cells: [[[u8; 4]; EDGE]; EDGE],
    rivers: [[u8; EDGE]; EDGE],
}

/// 相机周围的图，区块或相机所在的列变了才重算。
pub(super) struct Seas {
    pub map: Box<SeaMap>,
    made: Option<([i32; 2], u64, bool)>,
}

impl Seas {
    pub fn new() -> Self {
        Self {
            map: Box::new(SeaMap::zeroed()),
            made: None,
        }
    }

    pub fn follow(&mut self, open: &Open, eye: [f32; 2], channels: bool) -> bool {
        let half = EDGE as i32 / 2;
        let corner = eye.map(|v| (v / 16.).floor() as i32 - half);
        if self.made == Some((corner, open.changes, channels)) {
            return false;
        }
        self.made = Some((corner, open.changes, channels));
        self.map.corner = [corner[0] as f32, corner[1] as f32, 0., 0.];
        // 先横后竖，都从小到大累加。不能用滑动窗口减去旧值，舍入差会改变水色。
        let mut rows = open.samples(corner);
        if channels {
            super::biomes::channels::fill(&rows, &mut self.map.rivers);
        }
        for row in &mut rows {
            if row.iter().all(|p| p[0] == 0.) {
                continue;
            }
            // 后面的窗口不再读这一列，原地写回。
            for x in 0..EDGE {
                let mut sum = row[x];
                for p in &row[x + 1..x + SPAN] {
                    add(&mut sum, p);
                }
                row[x] = sum;
            }
        }
        for (cells, band) in self.map.cells.iter_mut().zip(rows.windows(SPAN)) {
            let mut sums = [[0.; 6]; EDGE];
            for row in band {
                for (sum, p) in sums.iter_mut().zip(row) {
                    add(sum, p);
                }
            }
            for (cell, [columns, wet, a, b, c, d]) in cells.iter_mut().zip(sums) {
                if columns == 0. {
                    *cell = [255, 0, 0, 0]; // 没加载的地方当清水。
                    continue;
                }
                let water = (a + b + c + d).max(1e-3);
                *cell = [seaward([columns, wet]), b / water, c / water, d / water]
                    .map(|v| (v * 255.).round() as u8);
            }
        }
        true
    }
}

/// 加载了几列、水有多少、四种水色各有多少。
pub(super) type Sums = [f32; 6];

fn add(sum: &mut Sums, p: &Sums) {
    for (total, value) in sum.iter_mut().zip(p) {
        *total += value;
    }
}

impl Open {
    fn samples(&self, corner: [i32; 2]) -> Vec<[Sums; WIDE]> {
        let [left, top] = corner.map(|v| v - AROUND as i32);
        let mut rows = vec![[[0.; 6]; WIDE]; WIDE];
        let sample = |column: &Column| {
            let [a, b, c, d] = column.tones;
            [1., column.open.clamp(0., 256.) / 256., a, b, c, d]
        };
        // 遍历散列表按容量付费。表小直接填已有列，表大时只查图内的列。
        if self.columns.capacity() <= 2 * WIDE * WIDE {
            for (&[x, z], column) in &self.columns {
                let x = x.wrapping_sub(left) as usize;
                let z = z.wrapping_sub(top) as usize;
                if x < WIDE && z < WIDE {
                    rows[z][x] = sample(column);
                }
            }
        } else {
            for (z, row) in rows.iter_mut().enumerate() {
                for (x, p) in row.iter_mut().enumerate() {
                    if let Some(column) = self.columns.get(&[left + x as i32, top + z as i32]) {
                        *p = sample(column);
                    }
                }
            }
        }
        rows
    }
}

/// 四周一共 `columns` 列，水盖住其中 `wet` 列，有几成像海。
fn seaward([columns, wet]: [f32; 2]) -> f32 {
    let t = ((wet / columns - SHARE[0]) / (SHARE[1] - SHARE[0])).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod equivalent;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_agrees_on_the_numbers() {
        let source = include_str!("../shaders/top/water_planar.wgsl");
        assert!(source.contains(&format!("const STILL = {STILL};")));
        assert!(source.contains(&format!("const SEA_MAP = {EDGE};")));
    }

    /// 第 `x` 列区块全是水时：零列往东是第 1 种水色，往西是原色。
    fn full(x: i32) -> (f32, Tones) {
        let mut tones = Tones::default();
        tones[usize::from(x >= 0)] = 256.;
        (256., tones)
    }

    /// 视距 `view`、相机在 `eye` 列时，把世界加载好；`wet` 给出一格是不是水。
    fn loaded(view: i32, eye: [i32; 2], wet: impl Fn(i32, i32) -> bool) -> Open {
        let mut open = Open::default();
        for x in -view..=view {
            for z in -view..=view {
                let (cx, cz) = (eye[0] + x, eye[1] + z);
                let cells = (0..256).map(|k| (cx * 16 + k % 16, cz * 16 + k / 16));
                let water = cells.filter(|&(x, z)| wet(x, z)).count() as f32;
                let tones = full(cx).1.map(|v| v / 256. * water);
                open.add([cx, 3, cz], (water, tones));
                open.add([cx, 4, cz], Default::default());
            }
        }
        open
    }

    /// 第 `at` 列有几成像海。
    fn sea(open: &Open, eye: [i32; 2], at: [i32; 2]) -> f32 {
        let mut seas = Seas::new();
        seas.follow(open, eye.map(|v| v as f32 * 16. + 8.), false);
        let [x, z] = [0, 1].map(|k| (at[k] - seas.map.corner[k] as i32) as usize);
        f32::from(seas.map.cells[z][x][0]) / 255.
    }

    /// 第 1 种水色从零列往东才有，跨过去要平缓。
    #[test]
    fn tones_blend_over_several_chunks() {
        let ocean = loaded(12, [0, 0], |_, _| true);
        let mut seas = Seas::new();
        seas.follow(&ocean, [8., 8.], false);
        let half = EDGE / 2;
        let share: Vec<u8> = (half - 5..half + 5)
            .map(|x| seas.map.cells[half][x][1])
            .collect();
        assert_eq!((share[0], share[9]), (0, 255));
        assert!(share.windows(2).all(|w| w[0] <= w[1] && w[1] - w[0] < 40));
    }

    #[test]
    fn a_sea_is_a_sea_and_a_river_a_river_at_every_view_distance() {
        for view in [2, 4, 8, 12] {
            let ocean = loaded(view, [0, 0], |_, _| true);
            assert_eq!(sea(&ocean, [0, 0], [0, 0]), 1., "视距 {view} 的大海");
            let river = loaded(view, [0, 0], |x, _| (-12..12).contains(&x));
            assert_eq!(sea(&river, [0, 0], [0, 0]), 0., "视距 {view} 的河");
        }
        let lake = loaded(8, [0, 0], |x, z| x.abs() < 30 && z.abs() < 25);
        assert_eq!(sea(&lake, [0, 0], [0, 0]), 0., "湖");
        let wide = loaded(8, [0, 0], |x, _| (-22..38).contains(&x));
        assert_eq!(sea(&wide, [0, 0], [0, 0]), 0., "六十格宽的河");
    }

    #[test]
    fn a_place_looks_the_same_wherever_one_comes_from() {
        // x 大于 0 是海，左边有一条二十格宽的河流进来。
        let coast = |x: i32, z: i32| x > 0 || (0..20).contains(&z);
        let at = |eye| {
            let open = loaded(8, eye, coast);
            [[-6, 0], [2, 0], [4, 0]].map(|p| sea(&open, eye, p))
        };
        let [river, shore, deep] = at([0, 0]);
        assert_eq!((river, deep), (0., 1.));
        assert!(shore > 0.1, "岸边慢慢变清：{shore}");
        assert_eq!(at([0, 0]), at([1, 2]));
    }

    #[test]
    fn unloading_undoes_loading() {
        let mut open = loaded(4, [0, 0], |_, _| true);
        for x in -4..=4 {
            for z in -4..=4 {
                open.remove([x, 3, z], full(x));
                open.remove([x, 4, z], Default::default());
            }
        }
        assert!(open.columns.is_empty());
        open.remove([0, 3, 0], full(0));
        assert_eq!(sea(&open, [0, 0], [0, 0]), 1., "没加载的地方当清水");
    }
}
