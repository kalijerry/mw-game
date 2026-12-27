//! 远景数据：一张正方形高度场和颜色，以及逐级取最大值的缩小层。

/// 一边的格数。
pub const SIZE: usize = 1024;
/// 一格的边长（方块）。
pub const CELL: i32 = 4;
/// 缩小层数：1024 缩到 1。
pub const LEVELS: u32 = 11;
/// 从中心到边缘的距离（方块）。
pub const REACH: f32 = (SIZE as i32 * CELL / 2) as f32;

/// 往四面各看多少格来数水面占几成，约等于近处水面看的三个区块。
const AROUND: usize = 14;

/// 一个取样点的远景。地面高度在相邻四点之间连成坡。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cell {
    /// 顶面的世界高度。
    pub top: f32,
    /// 顶面的颜色（显示编码）；是水面时为水本身的颜色。
    pub color: [u8; 3],
    /// 顶面是水时，水下的样子。
    pub water: Option<Bed>,
    /// 以这一点为西北角的那一格里的树。
    pub tree: Option<Tree>,
}

/// 水面以下。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bed {
    /// 水有几格深。
    pub depth: u8,
    /// 水底的颜色（显示编码）。
    pub color: [u8; 3],
    /// 水色编号，与网格里的水色标志相同，0 到 3。
    pub tone: u8,
}

/// 取样最多用几个线程。只占一半核心，剩下的留给区块载入。
const SAMPLERS: usize = 8;

// 本包不依赖世界库，保持与桌面传入的 Coord 同宽。
type Coord = i64;

fn sampler_threads() -> usize {
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    (cores / 2).clamp(1, SAMPLERS)
}

mod sampler;
use crate::tree::Tree;
pub use sampler::Sampler;

/// 一整片远景。各表都按 `x + z * SIZE` 排列。
pub struct Field {
    /// 第 0 格西北角的世界坐标（方块）。取样点在每格正中。
    pub origin: [i64; 2],
    /// 每个取样点的实地高度和水面高度，按 [`level_of`] 记；没有水时后一个是 0。
    pub ground: Vec<[u16; 2]>,
    /// 每个取样点东南边那一格里的树，压成一个数；没有树是 0。
    pub trees: Vec<u32>,
    /// 每格最高的东西有多高，逐级每 2×2 取最大值，用来跳过空处。
    pub bounds: Vec<Vec<u16>>,
    /// 每格顶面的颜色（显示编码）。a 为 255 是陆地，0 是水面。
    pub colors: Vec<[u8; 4]>,
    /// 水底的颜色，a 是深度。陆地为 0。
    pub beds: Vec<[u8; 4]>,
    /// 四周的水：第 1 到 3 种水色各占几成，a 是水面占几成。
    pub waters: Vec<[u8; 4]>,
    /// 水面一共有多大（平方格）。
    pub wet: f32,
}

impl Field {
    /// 以 `center` 附近为中心、对齐到格子的原点。
    pub fn origin_around(center: [i64; 2]) -> [i64; 2] {
        let cell = i64::from(CELL);
        center.map(|v| v.div_euclid(cell) * cell - SIZE as i64 / 2 * cell)
    }

    /// 创建一个空的滑动窗口，供同一取样源连续换图使用。
    pub fn sampler() -> Sampler {
        let empty = Cell {
            top: 0.,
            color: [0; 3],
            water: None,
            tree: None,
        };
        Sampler {
            origins: vec![None; SIZE],
            cells: vec![empty; SIZE * SIZE],
        }
    }

    /// 按 `column` 逐格取样，它收到格子中心的世界坐标。分行交给几个线程并行取样。
    pub fn build(origin: [i64; 2], column: impl Fn(i64, i64) -> Cell + Sync) -> Self {
        let mut cells = Self::sampler().cells;
        let rows = SIZE.div_ceil(sampler_threads());
        let step = Coord::from(CELL);
        let at = |o: Coord, i: usize| o + i as Coord * step + step / 2;
        std::thread::scope(|scope| {
            for (band, part) in cells.chunks_mut(rows * SIZE).enumerate() {
                let column = &column;
                scope.spawn(move || {
                    for (i, row) in part.chunks_mut(SIZE).enumerate() {
                        let z = at(origin[1], band * rows + i);
                        for (j, cell) in row.iter_mut().enumerate() {
                            *cell = column(at(origin[0], j), z);
                        }
                    }
                });
            }
        });
        Self::assemble(origin, cells)
    }

    fn assemble(origin: [i64; 2], cells: impl IntoIterator<Item = Cell>) -> Self {
        let mut ground = Vec::with_capacity(SIZE * SIZE);
        let mut trees = Vec::with_capacity(SIZE * SIZE);
        let mut rises = Vec::with_capacity(SIZE * SIZE);
        let mut colors = Vec::with_capacity(SIZE * SIZE);
        let mut beds = Vec::with_capacity(SIZE * SIZE);
        let mut tones = Vec::with_capacity(SIZE * SIZE);
        for cell in cells {
            let [r, g, b] = cell.color;
            ground.push(match cell.water {
                // 水底那一格的顶面比水面低 `depth` 格再多一点，差在水面本来就不满一格。
                Some(bed) => [
                    level_of(cell.top - f32::from(bed.depth)),
                    level_of(cell.top),
                ],
                None => [level_of(cell.top), 0],
            });
            trees.push(cell.tree.map_or(0, |t| t.pack()));
            rises.push(cell.tree.map_or(0, |t| t.rise.min(63)));
            colors.push([r, g, b, if cell.water.is_some() { 0 } else { 255 }]);
            beds.push(cell.water.map_or([0; 4], |w| {
                let [r, g, b] = w.color;
                [r, g, b, w.depth]
            }));
            tones.push(cell.water.map(|w| w.tone));
        }
        Self {
            origin,
            bounds: pyramid(tallest(&ground, &rises)),
            ground,
            trees,
            colors,
            beds,
            waters: waters_around(&tones, SIZE, AROUND),
            wet: tones.iter().flatten().count() as f32 * (CELL * CELL) as f32,
        }
    }
}

/// 每格四周 `around` 格以内的水，图外的不算。`tones` 是每格的水色编号，不是水的没有。
/// 给出第 1 到 3 种水色在水里各占几成，和水面一共占几成。
fn waters_around(tones: &[Option<u8>], side: usize, around: usize) -> Vec<[u8; 4]> {
    // 每一行仍用四角累计数核对整块邻域。最远只回看 2*around+1 行，旧行循环覆盖。
    let wide = side + 1;
    let rows = (2 * around + 2).min(wide);
    let index = |x: usize, z: usize| (z % rows) * wide + x;
    let mut sums = vec![[0u32; 4]; wide * rows];
    let span = |i: usize| (i.saturating_sub(around), (i + around + 1).min(side));
    let mut next = 0;
    let mut out = Vec::with_capacity(side * side);
    for z in 0..side {
        let (z0, z1) = span(z);
        for r in next..z1 {
            let mut row = [0; 4];
            for x in 0..side {
                if let Some(tone) = tones[r * side + x] {
                    row[usize::from(tone & 3)] += 1;
                }
                let above = sums[index(x + 1, r)];
                sums[index(x + 1, r + 1)] = std::array::from_fn(|k| above[k] + row[k]);
            }
        }
        next = z1;
        let at = |x, z| sums[index(x, z)];
        for x in 0..side {
            let (x0, x1) = span(x);
            let [a, b, c, d] = [at(x1, z1), at(x0, z0), at(x0, z1), at(x1, z0)];
            let near: [u32; 4] = std::array::from_fn(|k| a[k] + b[k] - c[k] - d[k]);
            let wet: u32 = near.iter().sum();
            let part = |n: u32, of: usize| (n as f32 / of.max(1) as f32 * 255.).round() as u8;
            let [_, first, second, third] = near.map(|n| part(n, wet as usize));
            out.push([first, second, third, part(wet, (x1 - x0) * (z1 - z0))]);
        }
    }
    out
}

/// 高度记成 1/32 格一档，记得下 -512 到 1535 格，再高再低的都按两头算。着色器里由 `metres` 还原。
pub fn level_of(height: f32) -> u16 {
    ((height + 512.) * 32.).round() as u16
}

/// 每格里最高的东西：四角的地面和水面，再加上树。
fn tallest(ground: &[[u16; 2]], rises: &[u8]) -> Vec<u16> {
    let high = |x: usize, z: usize| {
        let [land, water] = ground[z.min(SIZE - 1) * SIZE + x.min(SIZE - 1)];
        // 坡上取整最多抬高半格。
        land.saturating_add(16).max(water)
    };
    let mut out = Vec::with_capacity(SIZE * SIZE);
    for z in 0..SIZE {
        for x in 0..SIZE {
            let near = high(x, z).max(high(x + 1, z));
            let near = near.max(high(x, z + 1)).max(high(x + 1, z + 1));
            out.push(near.saturating_add(u16::from(rises[z * SIZE + x]) * 32));
        }
    }
    out
}

fn pyramid(finest: Vec<u16>) -> Vec<Vec<u16>> {
    let mut levels = vec![finest];
    for level in 1..LEVELS {
        levels.push(halve(&levels[level as usize - 1], SIZE >> (level - 1)));
    }
    levels
}

/// 下一级：每 2×2 取最大值，保证上层不低于它盖住的任何一格。
fn halve(level: &[u16], side: usize) -> Vec<u16> {
    let half = side / 2;
    let mut out = Vec::with_capacity(half * half);
    for z in 0..half {
        for x in 0..half {
            let i = z * 2 * side + x * 2;
            let top = level[i].max(level[i + 1]);
            out.push(top.max(level[i + side]).max(level[i + side + 1]));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarser_levels_never_hide_a_peak() {
        let level = [1, 2, 3, 9, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 7];
        let next = halve(&level, 4);
        assert_eq!(next, [2, 9, 5, 7]);
        assert_eq!(halve(&next, 2), [9]);
    }

    #[test]
    fn a_river_counts_as_half_wet_and_a_sea_as_all_wet() {
        let river: Vec<_> = (0..32 * 32)
            .map(|i| (12..19).contains(&(i % 32)).then_some(2))
            .collect();
        let near = waters_around(&river, 32, 3);
        assert_eq!(near[10 * 32 + 15], [0, 255, 0, 255]);
        assert_eq!(near[10 * 32 + 12], [0, 255, 0, 146]);
        assert_eq!(near[10 * 32 + 2], [0; 4]);
        let sea: Vec<_> = (0..64).map(|i| Some((i % 8 / 4) as u8)).collect();
        let near = waters_around(&sea, 8, 3);
        assert!(near.iter().all(|n| n[3] == 255));
        assert!(near[0][0] == 0 && near[7][0] == 255);
        assert!((100..160).contains(&near[3][0]), "{:?}", near[3]);
    }

    #[test]
    fn origin_is_aligned_and_centered() {
        assert_eq!(Field::origin_around([5, -5]), [-2044, -2056]);
    }
}
