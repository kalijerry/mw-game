//! 把已探索的列画成像素：地势明暗、水深着色，没探索的地方是暗色。

use crate::cache::{MapCache, Reader};
use crate::column::Column;
use crate::view::Viewport;
use mw_coord::Coord;

/// RGBA8 图像，行优先。
#[derive(Clone, Debug, PartialEq)]
pub struct Image {
    /// 图像宽度（像素）。
    pub width: u32,
    /// 图像高度（像素）。
    pub height: u32,
    /// 按行排列的 RGBA 像素。
    pub rgba: Vec<u8>,
}

const UNKNOWN: [u8; 3] = [20, 24, 30];
const DEEP: [f32; 3] = [20.0, 48.0, 120.0];
/// 浅水处和水色掺在一起的浅沙色，所有水面都用它，不看这一列实际的水底。
const SHOAL: [u8; 3] = [170, 165, 130];

fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (v as f32 * k).clamp(0.0, 255.0) as u8)
}

fn mix(a: [u8; 3], b: [f32; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f32 * (1.0 - t) + b[i] * t) as u8)
}

/// 高度深浅的基准高度。
const LEVEL: i32 = 64;

/// 地形的立体感画哪几样。默认两项都开。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Relief {
    /// 按坡度画明暗。
    pub slope: bool,
    /// 按高度画深浅。
    pub depth: bool,
}

impl Default for Relief {
    fn default() -> Self {
        Self {
            slope: true,
            depth: true,
        }
    }
}

/// 逐列上色。相邻的列连着问时很快。
pub(crate) struct Painter<'a> {
    here: Reader<'a>,
    /// 北、西两个邻居各用一个游标，跨区域边界时不来回换。
    north: Reader<'a>,
    west: Reader<'a>,
    relief: Relief,
    water: Option<[u8; 3]>,
}

impl<'a> Painter<'a> {
    pub fn new(cache: &'a MapCache) -> Self {
        Self {
            here: cache.reader(),
            north: cache.reader(),
            west: cache.reader(),
            relief: cache.relief(),
            water: cache.water_color(),
        }
    }

    /// 陆地一列的亮度：朝北、朝西的坡亮，背面暗；高处浅、低处深。
    fn light(&mut self, x: Coord, z: Coord, height: i32) -> f32 {
        let mut k = 1.0;
        if self.relief.slope {
            let step = |n: Option<Column>| n.map_or(0, |n| (height - n.height).clamp(-3, 3));
            let rise = step(self.north.get(x, z - 1)) + step(self.west.get(x - 1, z));
            k += rise.clamp(-4, 4) as f32 * 0.09;
        }
        if self.relief.depth {
            k *= 1.0 + ((height - LEVEL) as f32 / 90.0).clamp(-0.25, 0.3);
        }
        k
    }

    /// 列 `(x, z)` 的像素。只取决于这一列、北邻 `(x, z - 1)` 和西邻 `(x - 1, z)`。
    pub fn pixel(&mut self, x: Coord, z: Coord) -> [u8; 4] {
        let rgb = match self.here.get(x, z) {
            None => UNKNOWN,
            Some(col) => {
                if col.water > 0 {
                    // 水面只看水深。水底是沙是黏土都不透上来，否则浅水里会出现一块块别的颜色。
                    let depth = col.water.min(12) as f32 / 12.0;
                    match self.water {
                        None => mix(SHOAL, DEEP, 0.35 + 0.5 * depth),
                        // 材质包水色：越深越暗。
                        Some(w) => {
                            let deep = w.map(|v| f32::from(v) * (1.0 - 0.4 * depth));
                            mix(SHOAL, deep, 0.6 + 0.35 * depth)
                        }
                    }
                } else {
                    shade(col.color, self.light(x, z, col.height))
                }
            }
        };
        [rgb[0], rgb[1], rgb[2], 255]
    }
}

/// 渲染 `view` 范围内的地图。
pub fn render(cache: &MapCache, view: &Viewport) -> Image {
    let (w, h) = view.size;
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    let mut painter = Painter::new(cache);
    for py in 0..h {
        for px in 0..w {
            let (wx, wz) = view.to_world(px as f32 + 0.5, py as f32 + 0.5);
            rgba.extend_from_slice(&painter.pixel(wx.floor() as Coord, wz.floor() as Coord));
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}
