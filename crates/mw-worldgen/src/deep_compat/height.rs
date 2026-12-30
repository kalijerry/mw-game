//! 洁净室深层兼容地形预设：纯整数 Q12 定点噪声与宏观高度、气候模型。
//!
//! 仅使用独立盐值段 `0xB00..=0xB3F` 与自有整数混合函数，不复用既有 v1/v2 噪声模块，
//! 无浮点运算、无墙钟或线程依赖。所有世界坐标统一使用 64 位 [`Coord`]。

use crate::biome::Biome;
use crate::climate::ClimateSource;
use crate::terrain::HeightSource;
use mw_world::Coord;

/// Q12 定点数缩放因子：`1.0` 对应 `4096`。
pub const Q12: i64 = 4096;

/// 兼容高度段下界（含底部基岩层）。
pub const MIN_Y: Coord = -64;

/// 兼容高度段上界（含顶部天空空间）。
pub const MAX_Y: Coord = 319;

/// 兼容海平面高度。
pub const SEA_LEVEL: Coord = 62;

/// 自有域隔离标签，确保与既有世界生成散列域完全独立。
const DOMAIN_TAG: u64 = 0x4445_4550_434F_4D50;

/// 独立盐值段 `0xB00..=0xB3F`（经 `DOMAIN_TAG` 与 v1 `crate::hash` 隔离，使用 `DEEP_SALT_` 前缀避开 v2 盐表正则）。
pub(crate) const DEEP_SALT_CONTINENT: u32 = 0xB00;
pub(crate) const DEEP_SALT_HILLS: u32 = 0xB01;
pub(crate) const DEEP_SALT_DETAIL: u32 = 0xB02;
pub(crate) const DEEP_SALT_MICRO: u32 = 0xB03;
pub(crate) const DEEP_SALT_RIDGE: u32 = 0xB04;
pub(crate) const DEEP_SALT_WARP_X: u32 = 0xB08;
pub(crate) const DEEP_SALT_WARP_Z: u32 = 0xB09;
pub(crate) const DEEP_SALT_MOISTURE: u32 = 0xB10;
pub(crate) const DEEP_SALT_TEMP: u32 = 0xB11;
pub(crate) const DEEP_SALT_BEDROCK: u32 = 0xB20;
pub(crate) const DEEP_SALT_DEEP_STRATA: u32 = 0xB21;
pub(crate) const DEEP_SALT_CAVE_A: u32 = 0xB28;
pub(crate) const DEEP_SALT_CAVE_B: u32 = 0xB29;
pub(crate) const DEEP_SALT_CAVERN: u32 = 0xB2A;
pub(crate) const DEEP_SALT_ORE_CLUSTER: u32 = 0xB30;
pub(crate) const DEEP_SALT_ORE_SELECT: u32 = 0xB31;
pub(crate) const DEEP_SALT_GRAVEL_POCKET: u32 = 0xB32;

const SURFACE_MIN: Coord = MIN_Y + 12;
const SURFACE_MAX: Coord = MAX_Y - 12;
const Q12_HALF: i64 = Q12 / 2;
const LATTICE_SPAN: u64 = (Q12 as u64) * 2 + 1;

/// 两轮雪崩整数混淆（纯 64 位无符号乘法与位移）。
#[inline]
fn avalanche(mut x: u64) -> u64 {
    x ^= x >> 32;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^= x >> 32;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^ (x >> 32)
}

/// 三维坐标纯整数散列（隔离域 + 盐值）。
#[inline]
pub(crate) fn hash3_q(seed: i64, salt: u32, x: Coord, y: Coord, z: Coord) -> u64 {
    let mut h = avalanche((seed as u64) ^ DOMAIN_TAG ^ (u64::from(salt) << 32));
    h = avalanche(h ^ (x as u64));
    h = avalanche(h ^ (y as u64));
    avalanche(h ^ (z as u64))
}

/// 二维坐标纯整数散列（隔离域 + 盐值）。
#[inline]
pub(crate) fn hash2_q(seed: i64, salt: u32, x: Coord, z: Coord) -> u64 {
    hash3_q(seed, salt, x, 0, z)
}

/// 将 64 位散列均匀映射到 `-Q12..=Q12`。
#[inline]
fn lattice_q12(h: u64) -> i64 {
    ((u128::from(h) * u128::from(LATTICE_SPAN)) >> 64) as i64 - Q12
}

/// 对称五次缓动曲线，将 `rem / period` 映射为 Q12 权重 `0..=Q12`。
#[inline]
fn quintic_q12(rem: Coord, period: Coord) -> i64 {
    let den = i128::from(period);
    if den <= 0 {
        return if rem >= 0 { Q12 } else { 0 };
    }
    let o = i128::from(rem).clamp(0, den);
    let near = o.min(den - o);
    let t = ((near * i128::from(Q12) + den / 2) / den) as i64;
    let t2 = (t * t + Q12_HALF) >> 12;
    let t3 = (t2 * t + Q12_HALF) >> 12;
    let sub = ((15 * Q12 - 6 * t) * t + Q12_HALF) >> 12;
    let inner = 10 * Q12 - sub;
    let weight = ((t3 * inner + Q12_HALF) >> 12).clamp(0, Q12);
    if o == near {
        weight
    } else {
        Q12 - weight
    }
}

/// Q12 无偏线性插值。
#[inline]
pub(crate) fn lerp_q12(a: i64, b: i64, w: i64) -> i64 {
    let (a, b, w) = (i128::from(a), i128::from(b), i128::from(w.clamp(0, Q12)));
    (a + ((b - a) * w + i128::from(Q12_HALF)).div_euclid(i128::from(Q12))) as i64
}

/// 二维 Q12 平滑值噪声，输出范围 `-Q12..=Q12`。
pub(crate) fn value2_q12(seed: i64, salt: u32, x: Coord, z: Coord, period: Coord) -> i64 {
    let p = period.max(1);
    let (gx, rx) = (x.div_euclid(p), x.rem_euclid(p));
    let (gz, rz) = (z.div_euclid(p), z.rem_euclid(p));
    let (gx1, gz1) = (gx.wrapping_add(1), gz.wrapping_add(1));
    let wx = quintic_q12(rx, p);
    let wz = quintic_q12(rz, p);
    let n00 = lattice_q12(hash2_q(seed, salt, gx, gz));
    let n10 = lattice_q12(hash2_q(seed, salt, gx1, gz));
    let n01 = lattice_q12(hash2_q(seed, salt, gx, gz1));
    let n11 = lattice_q12(hash2_q(seed, salt, gx1, gz1));
    lerp_q12(lerp_q12(n00, n10, wx), lerp_q12(n01, n11, wx), wz)
}

/// 各向异性三维 Q12 平滑值噪声，输出范围 `-Q12..=Q12`。
pub(crate) fn value3_q12(
    seed: i64,
    salt: u32,
    x: Coord,
    y: Coord,
    z: Coord,
    period_xz: Coord,
    period_y: Coord,
) -> i64 {
    let (pxz, py) = (period_xz.max(1), period_y.max(1));
    let (gx, rx) = (x.div_euclid(pxz), x.rem_euclid(pxz));
    let (gy, ry) = (y.div_euclid(py), y.rem_euclid(py));
    let (gz, rz) = (z.div_euclid(pxz), z.rem_euclid(pxz));
    let (gx1, gy1, gz1) = (gx.wrapping_add(1), gy.wrapping_add(1), gz.wrapping_add(1));
    let (wx, wy, wz) = (
        quintic_q12(rx, pxz),
        quintic_q12(ry, py),
        quintic_q12(rz, pxz),
    );
    let sample = |ax, ay, az| lattice_q12(hash3_q(seed, salt, ax, ay, az));
    let c00 = lerp_q12(sample(gx, gy, gz), sample(gx1, gy, gz), wx);
    let c10 = lerp_q12(sample(gx, gy1, gz), sample(gx1, gy1, gz), wx);
    let c01 = lerp_q12(sample(gx, gy, gz1), sample(gx1, gy, gz1), wx);
    let c11 = lerp_q12(sample(gx, gy1, gz1), sample(gx1, gy1, gz1), wx);
    lerp_q12(lerp_q12(c00, c10, wy), lerp_q12(c01, c11, wy), wz)
}

/// 采样某列的温度与湿度（均为 Q12，范围 `-Q12..=Q12`）。
pub(crate) fn sample_climate(seed: i64, x: Coord, z: Coord) -> (i64, i64) {
    let temp = value2_q12(seed, DEEP_SALT_TEMP, x, z, 256);
    let moist = value2_q12(seed, DEEP_SALT_MOISTURE, x, z, 256);
    (temp, moist)
}

/// 计算某列的连续地表高度（单位：格，已夹紧至 [`SURFACE_MIN`]..=[`SURFACE_MAX`]）。
pub(crate) fn surface_coord(seed: i64, x: Coord, z: Coord) -> Coord {
    let warp_x = (i128::from(value2_q12(seed, DEEP_SALT_WARP_X, x, z, 128)) * 18)
        .div_euclid(i128::from(Q12)) as Coord;
    let warp_z = (i128::from(value2_q12(seed, DEEP_SALT_WARP_Z, x, z, 128)) * 18)
        .div_euclid(i128::from(Q12)) as Coord;
    let wx = x.saturating_add(warp_x);
    let wz = z.saturating_add(warp_z);

    let continent = i128::from(value2_q12(seed, DEEP_SALT_CONTINENT, wx, wz, 512));
    let hills = i128::from(value2_q12(seed, DEEP_SALT_HILLS, wx, wz, 192));
    let detail = i128::from(value2_q12(seed, DEEP_SALT_DETAIL, wx, wz, 64));
    let micro = i128::from(value2_q12(seed, DEEP_SALT_MICRO, x, z, 24));
    let ridge_raw = i128::from(value2_q12(seed, DEEP_SALT_RIDGE, wx, wz, 160));
    let q = i128::from(Q12);

    // 陆地与海盆的宏观起伏。
    let base_q12 = if continent < -350 {
        let drop = ((-350 - continent).min(1800) * 34) / 1800;
        (68 - drop) * q
    } else {
        let rise = ((continent + 350).min(1800) * 28) / 1800;
        (68 + rise) * q
    };

    // 海洋区减弱丘陵幅值，避免海底过于破碎。
    let hill_amp = if continent < -350 { 10 } else { 22 };
    let hill_q12 = hills * hill_amp;

    // 仅在高大陆区域平滑抬升山脊。
    let ridge_q12 = if continent > 250 {
        let ramp = (continent - 250).min(1500) * q / 1500;
        let crest = q - ridge_raw.abs();
        let crest_sq = (crest * crest) / q;
        (ramp * crest_sq * 110) / (q * q)
    } else {
        0
    };

    let fine_q12 = detail * 6 + micro * 2;
    let total_q12 = base_q12 + hill_q12 + ridge_q12 + fine_q12;
    let blocks = (total_q12 + i128::from(Q12_HALF)).div_euclid(q) as Coord;
    blocks.clamp(SURFACE_MIN, SURFACE_MAX)
}

/// 深层兼容预设的高度来源。
#[derive(Clone, Copy, Debug, Default)]
pub struct DeepCompatHeight;

impl HeightSource for DeepCompatHeight {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        surface_coord(seed, x, z)
    }
}

/// 深层兼容预设的气候来源（映射至既有 [`Biome`] 枚举供出生点搜索使用）。
#[derive(Clone, Copy, Debug, Default)]
pub struct DeepCompatClimate;

impl ClimateSource for DeepCompatClimate {
    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
        let (temp, moist) = sample_climate(seed, x, z);
        let bucket = |v: i64| ((v + Q12).clamp(0, 2 * Q12 - 1) * 5 / (2 * Q12)) as usize;
        (bucket(temp), bucket(moist))
    }

    fn node_spacing(&self) -> i64 {
        256
    }

    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        let (temp, moist) = sample_climate(seed, x, z);
        if temp < -1800 {
            Biome::SnowRidge
        } else if temp < -900 {
            if moist > 400 {
                Biome::Taiga
            } else {
                Biome::Tundra
            }
        } else if temp > 1400 && moist < -900 {
            Biome::RedSand
        } else if temp > 1000 && moist < 0 {
            Biome::Scrub
        } else if moist > 1400 {
            if temp > 600 {
                Biome::Rainforest
            } else {
                Biome::Wetland
            }
        } else if surface_coord(seed, x, z) > 105 {
            Biome::Highland
        } else {
            Biome::Meadow
        }
    }
}
