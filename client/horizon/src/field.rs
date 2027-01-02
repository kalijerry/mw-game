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

mod bounds;
mod packed;
mod sampler;
mod waters;
use crate::tree::Tree;
use packed::PackedCell;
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
    /// 每格顶面的颜色（显示编码）。a 为 255 是陆地，254 是建筑，0 是水面。
    pub colors: Vec<[u8; 4]>,
    /// 水底的颜色，a 是深度。陆地为 0。
    pub beds: Vec<[u8; 4]>,
    /// 四周的水：第 1 到 3 种水色各占几成，a 是水面占几成。
    pub waters: Vec<[u8; 4]>,
    /// 水面一共有多大（平方格）。
    pub wet: f32,
}

impl Field {
    /// 在组装完的副本上覆盖建筑顶面，只抬升受影响四格及其祖先的剔除上界。
    pub fn raise(&mut self, x: usize, z: usize, top: f32, rgb: [u8; 3]) {
        if x >= SIZE || z >= SIZE {
            return;
        }
        let i = x + SIZE * z;
        let y = level_of(top);
        if self.ground[i].into_iter().max().unwrap_or_default() > y {
            return;
        }
        self.ground[i] = [y, 0];
        self.colors[i] = [rgb[0], rgb[1], rgb[2], 254];
        self.trees[i] = 0;
        self.beds[i] = [0; 4];
        self.waters[i] = [0; 4];
        for row in z.saturating_sub(1)..=z {
            for col in x.saturating_sub(1)..=x {
                let rise = ((self.trees[col + SIZE * row] >> 16) & 63) as u16;
                let bound = y.saturating_add(16 + rise * 32);
                for (level, data) in self.bounds.iter_mut().enumerate() {
                    let index = (col >> level) + (SIZE >> level) * (row >> level);
                    if data[index] >= bound {
                        break;
                    }
                    data[index] = bound;
                }
            }
        }
    }

    /// 以 `center` 附近为中心、对齐到格子的原点。
    pub fn origin_around(center: [i64; 2]) -> [i64; 2] {
        let cell = i64::from(CELL);
        center.map(|v| v.div_euclid(cell) * cell - SIZE as i64 / 2 * cell)
    }

    /// 创建一个空的滑动窗口，供同一取样源连续换图使用。
    pub fn sampler() -> Sampler {
        Sampler::new()
    }

    /// 按 `column` 逐格取样，它收到格子中心的世界坐标。分行交给几个线程并行取样。
    pub fn build(origin: [i64; 2], column: impl Fn(i64, i64) -> Cell + Sync) -> Self {
        Self::sampler().recenter(origin, column)
    }

    fn assemble<'a>(
        origin: [i64; 2],
        rows: impl Iterator<Item = &'a [PackedCell]>,
        start: usize,
        expired: &impl Fn() -> bool,
    ) -> Option<Self> {
        if expired() {
            return None;
        }
        let count = SIZE * SIZE;
        let mut ground = Vec::with_capacity(count);
        let mut trees = Vec::with_capacity(count);
        let mut colors = Vec::with_capacity(count);
        let mut beds = Vec::with_capacity(count);
        let mut tones = Vec::with_capacity(count);
        let mut wet = 0;
        for (z, row) in rows.enumerate() {
            if z % 32 == 0 && expired() {
                return None;
            }
            let (tail, head) = row.split_at(start);
            for slice in [head, tail] {
                for cell in slice {
                    ground.push(cell.ground);
                    trees.push(cell.tree());
                    colors.push(cell.color);
                    beds.push(cell.bed);
                    let tone = cell.tone();
                    tones.push(tone);
                    wet += usize::from(tone != 0);
                }
            }
        }
        let bounds = bounds::pyramid(&ground, &trees, expired)?;
        let waters = if wet == 0 {
            vec![[0; 4]; count]
        } else {
            waters::around(&tones, SIZE, AROUND, expired)?
        };
        if expired() {
            return None;
        }
        Some(Self {
            origin,
            ground,
            trees,
            bounds,
            colors,
            beds,
            waters,
            wet: wet as f32 * (CELL * CELL) as f32,
        })
    }
}

/// 低地沿用 1/32 格，超过 512 格改为 1/8 格，保留最高 4607 格的雪峰。
/// 上界仍按每格 32 档向上取整，跨精度边界时只会多覆盖空格。
pub fn level_of(height: f32) -> u16 {
    ((height.min(512.) + 512.) * 32. + (height - 512.).max(0.) * 8.).round() as u16
}

/// 与着色器的 `metres` 对齐，还原整张高度场的上界。
pub(crate) fn metres(level: u16) -> f32 {
    f32::from(level.min(32768)) / 32. - 512. + f32::from(level.saturating_sub(32768)) / 8.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_river_counts_as_half_wet_and_a_sea_as_all_wet() {
        let river: Vec<_> = (0..32 * 32)
            .map(|i| if (12..19).contains(&(i % 32)) { 3 } else { 0 })
            .collect();
        let near = waters::around(&river, 32, 3, &|| false).unwrap();
        assert_eq!(near[10 * 32 + 15], [0, 255, 0, 255]);
        assert_eq!(near[10 * 32 + 12], [0, 255, 0, 146]);
        assert_eq!(near[10 * 32 + 2], [0; 4]);
        let sea: Vec<_> = (0..64).map(|i| (i % 8 / 4 + 1) as u8).collect();
        let near = waters::around(&sea, 8, 3, &|| false).unwrap();
        assert!(near.iter().all(|n| n[3] == 255));
        assert!(near[0][0] == 0 && near[7][0] == 255);
        assert!((100..160).contains(&near[3][0]), "{:?}", near[3]);
    }

    #[test]
    fn origin_is_aligned_and_centered() {
        assert_eq!(Field::origin_around([5, -5]), [-2044, -2056]);
    }
}
