//! 持久编号手持地图画：5 档比例（1:1 至 1:16）、地表采样、旗帜地标、锁定冻结与无损编解码。
//!
//! 像素固定为 `128×128` RGBA8：`a == 0` 表示尚未探索，`a == 255` 表示已绘制地表。
//! 地图永远北在上（`-Z`），东在 `+X`；世界坐标全部采用 64 位 [`Coord`]。

use crate::column::MapSource;
use mw_coord::Coord;

/// 单张手持地图的像素边长。
pub const SHEET_SIZE: usize = 128;
/// 单张地图像素总数（`128 * 128`）。
pub const SHEET_PIXELS: usize = SHEET_SIZE * SHEET_SIZE;
/// 最高比例档位：0..=4 分别对应 `1:1`、`1:2`、`1:4`、`1:8`、`1:16`。
pub const MAX_SCALE: u8 = 4;
const LEVEL: i32 = 64;
const DEEP: [f32; 3] = [20.0, 48.0, 120.0];
const SHOAL: [u8; 3] = [170, 165, 130];

/// 某比例档位下每个像素代表的方块边长（1、2、4、8、16）。
pub fn cells_per_pixel(scale: u8) -> Coord {
    1_i64 << scale.min(MAX_SCALE)
}

/// 某比例档位下单张地图覆盖的世界边长（128..=2048 格）。
pub fn sheet_span(scale: u8) -> Coord {
    cells_per_pixel(scale) * SHEET_SIZE as Coord
}

/// 将任意世界坐标对齐到该比例档位的拼接网格中心，使相邻地图画墙严丝合缝。
pub fn snap_center(x: Coord, z: Coord, scale: u8) -> (Coord, Coord) {
    let span = sheet_span(scale);
    let half = span / 2;
    let snap = |v: Coord| v.div_euclid(span) * span + half;
    (snap(x), snap(z))
}

/// 地图上标注的彩色旗帜地标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BannerMark {
    /// 旗帜世界 X 坐标。
    pub x: Coord,
    /// 旗帜世界 Z 坐标。
    pub z: Coord,
    /// 旗帜 RGB 颜色。
    pub color: [u8; 3],
    /// 地标显示名称（可为空）。
    pub label: String,
}

/// 一张持久编号的世界地图。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MapSheet {
    /// 全局唯一地图编号。
    pub id: u64,
    /// 所属维度标识（例如 `base:overworld`）。
    pub dim: String,
    /// 比例档位（0..=4 对应 1:1..=1:16）。
    pub scale: u8,
    /// 地图覆盖中心 X 坐标。
    pub center_x: Coord,
    /// 地图覆盖中心 Z 坐标。
    pub center_z: Coord,
    /// 玻璃板锁定后不再随地形改动更新。
    pub locked: bool,
    /// 内容修订号，每次像素或地标变化时递增。
    pub version: u64,
    /// 行优先 `128×128` RGBA8 像素缓冲。
    pub pixels: Vec<u8>,
    /// 已添加的彩色旗帜地标。
    pub banners: Vec<BannerMark>,
}

fn shade(c: [u8; 3], k: f32) -> [u8; 3] {
    c.map(|v| (f32::from(v) * k).clamp(0.0, 255.0) as u8)
}

fn mix(a: [u8; 3], b: [f32; 3], t: f32) -> [u8; 3] {
    [0, 1, 2].map(|i| (f32::from(a[i]) * (1.0 - t) + b[i] * t) as u8)
}

impl MapSheet {
    /// 创建一张网格对齐的空白编号地图。
    pub fn new(id: u64, dim: impl Into<String>, x: Coord, z: Coord, scale: u8) -> Self {
        let scale = scale.min(MAX_SCALE);
        let (center_x, center_z) = snap_center(x, z, scale);
        Self {
            id,
            dim: dim.into(),
            scale,
            center_x,
            center_z,
            locked: false,
            version: 1,
            pixels: vec![0; SHEET_PIXELS * 4],
            banners: Vec::new(),
        }
    }

    /// 地图左上角（最小 X、最小 Z）的世界坐标。
    pub fn origin(&self) -> (Coord, Coord) {
        let half = sheet_span(self.scale) / 2;
        (self.center_x - half, self.center_z - half)
    }

    /// 像素 `(px, py)` 对应的 RGBA 值；越界返回 `None`。
    pub fn pixel(&self, px: usize, py: usize) -> Option<[u8; 4]> {
        if px >= SHEET_SIZE || py >= SHEET_SIZE {
            return None;
        }
        let i = (py * SHEET_SIZE + px) * 4;
        Some([
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ])
    }

    /// 直接写入像素（主要供测试与同步应用使用）。返回是否改变。
    pub fn set_pixel(&mut self, px: usize, py: usize, rgba: [u8; 4]) -> bool {
        if px >= SHEET_SIZE || py >= SHEET_SIZE {
            return false;
        }
        let i = (py * SHEET_SIZE + px) * 4;
        if self.pixels[i..i + 4] == rgba {
            return false;
        }
        self.pixels[i..i + 4].copy_from_slice(&rgba);
        true
    }

    /// 以 `(wx, wz)` 为中心按半径采样并绘制像素。锁定地图直接返回 `false`。
    pub fn paint_around(
        &mut self,
        source: &dyn MapSource,
        wx: Coord,
        wz: Coord,
        near_y: i32,
        radius_blocks: i32,
    ) -> bool {
        if self.locked || radius_blocks <= 0 {
            return false;
        }
        let step = cells_per_pixel(self.scale);
        let (ox, oz) = self.origin();
        let rad = Coord::from(radius_blocks);
        let px0 = (wx - rad - ox)
            .div_euclid(step)
            .clamp(0, SHEET_SIZE as i64 - 1) as usize;
        let px1 = (wx + rad - ox)
            .div_euclid(step)
            .clamp(0, SHEET_SIZE as i64 - 1) as usize;
        let py0 = (wz - rad - oz)
            .div_euclid(step)
            .clamp(0, SHEET_SIZE as i64 - 1) as usize;
        let py1 = (wz + rad - oz)
            .div_euclid(step)
            .clamp(0, SHEET_SIZE as i64 - 1) as usize;
        let rad_sq = i128::from(rad) * i128::from(rad);
        let mut changed = false;
        for py in py0..=py1 {
            let cz = oz + (py as Coord) * step + step / 2;
            let dz = i128::from(cz - wz);
            for px in px0..=px1 {
                let cx = ox + (px as Coord) * step + step / 2;
                let dx = i128::from(cx - wx);
                if dx * dx + dz * dz > rad_sq {
                    continue;
                }
                let Some(col) = source.column(cx, cz, near_y) else {
                    continue;
                };
                let rgb = if col.water > 0 {
                    let depth = f32::from(col.water.min(12)) / 12.0;
                    mix(SHOAL, DEEP, 0.35 + 0.5 * depth)
                } else {
                    let north = source
                        .column(cx, cz - step, near_y)
                        .map_or(col.height, |n| n.height);
                    let west = source
                        .column(cx - step, cz, near_y)
                        .map_or(col.height, |n| n.height);
                    let rise = (col.height - north).clamp(-3, 3) + (col.height - west).clamp(-3, 3);
                    let k = (1.0 + rise.clamp(-4, 4) as f32 * 0.09)
                        * (1.0 + ((col.height - LEVEL) as f32 / 90.0).clamp(-0.25, 0.3));
                    shade(col.color, k)
                };
                if self.set_pixel(px, py, [rgb[0], rgb[1], rgb[2], 255]) {
                    changed = true;
                }
            }
        }
        if changed {
            self.version = self.version.saturating_add(1);
        }
        changed
    }

    /// 切换指定坐标处的彩色旗帜地标；锁定地图不可修改。
    /// 添加或更新返回 `true`，移除或被锁返回 `false`。
    pub fn toggle_banner(&mut self, x: Coord, z: Coord, color: [u8; 3], label: String) -> bool {
        if self.locked {
            return false;
        }
        self.version = self.version.saturating_add(1);
        if let Some(pos) = self.banners.iter().position(|b| b.x == x && b.z == z) {
            self.banners.remove(pos);
            return false;
        }
        self.banners.push(BannerMark { x, z, color, label });
        true
    }

    /// 世界坐标换算为地图像素坐标（不在本图范围内时返回 `None`）。
    pub fn world_to_pixel(&self, x: Coord, z: Coord) -> Option<(usize, usize)> {
        let (ox, oz) = self.origin();
        let step = cells_per_pixel(self.scale);
        let px = (x - ox).div_euclid(step);
        let py = (z - oz).div_euclid(step);
        if (0..SHEET_SIZE as i64).contains(&px) && (0..SHEET_SIZE as i64).contains(&py) {
            Some((px as usize, py as usize))
        } else {
            None
        }
    }

    /// 基于当前地图放大一档比例（覆盖范围翻倍，网格重对齐并下采样拷贝已探索像素）。
    pub fn scale_up(&self, next_id: u64) -> Option<Self> {
        if self.locked || self.scale >= MAX_SCALE {
            return None;
        }
        let mut out = Self::new(
            next_id,
            self.dim.clone(),
            self.center_x,
            self.center_z,
            self.scale + 1,
        );
        let old_step = cells_per_pixel(self.scale);
        let (old_ox, old_oz) = self.origin();
        for py in 0..SHEET_SIZE {
            for px in 0..SHEET_SIZE {
                let wx = old_ox + (px as Coord) * old_step;
                let wz = old_oz + (py as Coord) * old_step;
                let Some(rgba) = self.pixel(px, py) else {
                    continue;
                };
                if rgba[3] == 0 {
                    continue;
                }
                if let Some((nx, ny)) = out.world_to_pixel(wx, wz) {
                    out.set_pixel(nx, ny, rgba);
                }
            }
        }
        out.banners = self.banners.clone();
        Some(out)
    }

    /// 生成一张内容完全一致的锁定快照（玻璃板锁定），后续地形改动不会影响该快照。
    pub fn locked_copy(&self, next_id: u64) -> Self {
        let mut out = self.clone();
        out.id = next_id;
        out.locked = true;
        out.version = self.version.saturating_add(1);
        out
    }

    /// 已探索像素数量。
    pub fn explored_count(&self) -> usize {
        self.pixels.chunks_exact(4).filter(|p| p[3] != 0).count()
    }
}
