//! 高度来源：纯整数 Q12 定点数多层平滑噪声叠加，含无损旋转丘陵、平滑台地、山脉与域扭曲河流。

use crate::climate::LatticeClimate;
use crate::lattice::Layer;
use crate::relief::relief_q12_at;
use crate::smooth_noise::{
    mix_q12, rotated_grad2_q12, smooth_abs_q12, smooth_pos_q12, smoothstep_q12, value2_q12,
    value2_q12_subblock, SCALE, SUB_SCALE,
};
use mw_world::Coord;

pub const SEA_LEVEL: i64 = 62;

/// 返回地表最高实心方块的 y。实现必须是只依赖种子和坐标的纯函数。
pub trait HeightSource: Send + Sync {
    fn surface(&self, seed: i64, x: i64, z: i64) -> i64;

    /// 自定义山系，标准地形无需分配。
    fn mountains(&self) -> Option<&crate::mountains::Mountains> {
        None
    }

    /// 地貌及覆盖层，区块生成时由列缓存共享。
    fn land_column(&self, x: Coord, z: Coord) -> Option<crate::mountains::Surface> {
        self.mountains().map(|map| map.sample(x, z))
    }

    /// 以 (x, z) 为最小角的 16×16 范围内，地表高度的保守闭区间。
    fn surface_bounds(&self, _seed: i64, _x: Coord, _z: Coord) -> Option<(Coord, Coord)> {
        None
    }
}

#[derive(Clone, Debug)]
pub struct LayeredTerrain {
    pub base: i64,
    pub hills: Vec<Layer>,
    pub mountain: Layer,
    pub river: Layer,
    /// 台地遮罩：取值较高处平滑淡入平台，低处与水线附近淡出。
    pub terrace: Layer,
    pub terrace_step: i64,
    /// 大陆尺度：很低处是海洋盆地，很高处是山脉。
    pub continent: Layer,
    /// 山脊：山脉里取 `RIDGE_AMP - smooth_abs(值)` 作为脊线，脊线最高。
    pub ridge: Layer,
    /// 决定各处起伏强弱的气候，与生态选择用同一份默认参数。
    pub climate: LatticeClimate,
    /// 孤立岩丘的位置。
    pub crag: Layer,
}

impl Default for LayeredTerrain {
    fn default() -> Self {
        LayeredTerrain {
            base: 66,
            hills: vec![
                Layer::new(0x101, 256, 24),
                Layer::new(0x102, 96, 8),
                Layer::new(0x103, 36, 2),
            ],
            mountain: Layer::new(0x110, 192, 60),
            river: Layer::new(0x120, 128, 32),
            terrace: Layer::new(0x130, 160, 20),
            terrace_step: 6,
            continent: Layer::new(0x140, 640, 100),
            ridge: Layer::new(0x141, 112, 48),
            climate: LatticeClimate::default(),
            crag: Layer::new(0x150, 40, 100),
        }
    }
}

const SURFACE_BOUNDS: (Coord, Coord) = (4, 230);
const OCEAN_FROM: i64 = 28;
const OCEAN_FULL: i64 = 60;
const RANGE_FROM: i64 = 26;
const RANGE_FULL: i64 = 58;
const RIDGE_AMP: i64 = 48;
const DEEP_DROP: i64 = 34;
const CALM_NEAR: i64 = 200;
const CALM_FAR: i64 = 600;
const CRAG_FROM: i64 = 42;
const CRAG_SHORE: i64 = 12;
const TERRACE_RELIEF: i64 = 45;
const TERRACE_FROM: i64 = 5;
const TERRACE_FULL: i64 = 14;
const RIVER_REACH: i64 = 22;
/// 地形域扭曲盐值段（严格限定 `0x160..=0x167`）。
const HILL_WARP: (u32, u32) = (0x160, 0x161);
const RIVER_WARP: (u32, u32, u32, u32) = (0x162, 0x163, 0x164, 0x165);

#[inline]
fn q12_to_sub(v_q12: i64) -> i128 {
    (i128::from(v_q12) * SUB_SCALE + i128::from(SCALE / 2)).div_euclid(i128::from(SCALE))
}

#[inline]
fn mul_pct_q12(v: i64, pct_q12: i64) -> i64 {
    (i128::from(v) * i128::from(pct_q12) / i128::from(100 * SCALE)) as i64
}

impl LayeredTerrain {
    fn terraced_q12(&self, h_q12: i64) -> i64 {
        let step_q12 = self.terrace_step.max(1) * SCALE;
        let (q, t) = (h_q12.div_euclid(step_q12), h_q12.rem_euclid(step_q12));
        let flat = step_q12 * 35 / 100;
        q * step_q12 + mix_q12(0, step_q12, smoothstep_q12(t, flat, step_q12))
    }

    #[cfg(test)]
    fn terraced(&self, h: i64) -> i64 {
        (self.terraced_q12(h * SCALE) + SCALE / 2).div_euclid(SCALE)
    }

    fn sample_hills_q12(&self, seed: i64, sx: i128, sz: i128) -> i64 {
        let ver = self.hills.first().map_or(1, |l| l.version);
        let wx = rotated_grad2_q12(ver, seed, HILL_WARP.0, 128, 10, 1, sx, sz);
        let wz = rotated_grad2_q12(ver, seed, HILL_WARP.1, 128, 10, 2, sx, sz);
        let (hsx, hsz) = (sx + q12_to_sub(wx), sz + q12_to_sub(wz));
        self.hills
            .iter()
            .enumerate()
            .map(|(i, l)| {
                if i == 0 {
                    // 主丘陵层保留五次值噪声骨架，维持既有种子宏观陆海与地形分布。
                    value2_q12_subblock(l.version, seed, l.purpose, l.spacing, l.amp, hsx, hsz)
                } else {
                    let rot = (i as u8) & 3;
                    rotated_grad2_q12(l.version, seed, l.purpose, l.spacing, l.amp, rot, hsx, hsz)
                }
            })
            .sum()
    }

    fn sample_river_dist_q12(&self, seed: i64, sx: i128, sz: i128) -> i64 {
        let (v, s, a) = (self.river.version, self.river.spacing, self.river.amp);
        let cx = rotated_grad2_q12(v, seed, RIVER_WARP.0, 160, 22, 1, sx, sz);
        let cz = rotated_grad2_q12(v, seed, RIVER_WARP.1, 160, 22, 2, sx, sz);
        let fx = rotated_grad2_q12(v, seed, RIVER_WARP.2, 64, 4, 2, sx, sz);
        let fz = rotated_grad2_q12(v, seed, RIVER_WARP.3, 64, 4, 3, sx, sz);
        let (rsx, rsz) = (sx + q12_to_sub(cx + fx), sz + q12_to_sub(cz + fz));
        let val = value2_q12_subblock(v, seed, self.river.purpose, s, a, rsx, rsz);
        smooth_abs_q12(val, 3 * SCALE / 2) - 3 * SCALE / 2
    }

    fn bed_ripple_q12(&self, seed: i64, sx: i128, sz: i128) -> i64 {
        self.hills.get(1).map_or(0, |l| {
            rotated_grad2_q12(l.version, seed, l.purpose, l.spacing, l.amp, 2, sx, sz)
        })
    }
}

impl HeightSource for LayeredTerrain {
    fn surface_bounds(&self, _seed: i64, _x: Coord, _z: Coord) -> Option<(Coord, Coord)> {
        Some(SURFACE_BOUNDS)
    }

    fn surface(&self, seed: i64, x: i64, z: i64) -> i64 {
        let (sx, sz) = (i128::from(x) * SUB_SCALE, i128::from(z) * SUB_SCALE);
        let (hills_pct, peaks_pct) = relief_q12_at(&self.climate, seed, x, z);
        let hills = mul_pct_q12(self.sample_hills_q12(seed, sx, sz), hills_pct);
        let t = &self.terrace;
        let mask = value2_q12(t.version, seed, t.purpose, t.spacing, t.amp, x, z);
        let w_mask = smoothstep_q12(mask, TERRACE_FROM * SCALE, TERRACE_FULL * SCALE);
        let mut h = self.base * SCALE + mix_q12(hills, hills * TERRACE_RELIEF / 100, w_mask);
        let w_water = smoothstep_q12(h, (SEA_LEVEL + 2) * SCALE, (SEA_LEVEL + 8) * SCALE);
        let w_terrace = mix_q12(0, w_mask, w_water);
        if w_terrace > 0 {
            h = mix_q12(h, self.terraced_q12(h), w_terrace);
        }
        let cg = &self.crag;
        let cv = value2_q12(cg.version, seed, cg.purpose, cg.spacing, cg.amp, x, z);
        let crag = smooth_pos_q12(cv - CRAG_FROM * SCALE, 6 * SCALE);
        if crag > 0 && h > SEA_LEVEL * SCALE {
            let shore = smoothstep_q12(h, SEA_LEVEL * SCALE, (SEA_LEVEL + CRAG_SHORE) * SCALE);
            h += mix_q12(0, mul_pct_q12(crag, peaks_pct) / 2, shore);
        }
        let dist = if x.unsigned_abs().max(z.unsigned_abs()) >= CALM_FAR as u64 {
            CALM_FAR
        } else {
            (x * x + z * z).isqrt()
        };
        let open = smoothstep_q12(dist, CALM_NEAR, CALM_FAR);
        let cn = &self.continent;
        let c_raw = value2_q12(cn.version, seed, cn.purpose, cn.spacing, cn.amp, x, z);
        let c = mix_q12(0, c_raw, open);
        if c > RANGE_FROM * SCALE {
            let w = smoothstep_q12(c, RANGE_FROM * SCALE, RANGE_FULL * SCALE);
            let rg = &self.ridge;
            let raw =
                rotated_grad2_q12(rg.version, seed, rg.purpose, rg.spacing, rg.amp, 1, sx, sz);
            let ridge = (RIDGE_AMP * SCALE - smooth_abs_q12(raw, 4 * SCALE)).max(0);
            h += mix_q12(0, 24 * SCALE + ridge * 3 / 2, mix_q12(0, w, w));
        }
        let mt = &self.mountain;
        let mv = value2_q12_subblock(mt.version, seed, mt.purpose, mt.spacing, mt.amp, sx, sz);
        let peak = smooth_pos_q12(mv - 24 * SCALE, 6 * SCALE);
        if peak > 0 {
            h += peak * 3 / 2;
        }
        let d = self.sample_river_dist_q12(seed, sx, sz);
        let reach = RIVER_REACH * SCALE;
        if d < reach {
            let s = smoothstep_q12(d, reach, 0);
            let bed_base = (SEA_LEVEL - 3) * SCALE + d * 3 / 2;
            let w_rip = smoothstep_q12((bed_base - SEA_LEVEL * SCALE).abs(), 2 * SCALE, 6 * SCALE);
            let bed = bed_base + mix_q12(0, self.bed_ripple_q12(seed, sx, sz) / 2, w_rip);
            h -= mix_q12(0, smooth_pos_q12(h - bed, 2 * SCALE), s);
        }
        if c < -OCEAN_FROM * SCALE {
            let w = smoothstep_q12(-c, OCEAN_FROM * SCALE, OCEAN_FULL * SCALE);
            let floor_base = (SEA_LEVEL - 4) * SCALE - mix_q12(0, DEEP_DROP * SCALE, w);
            let w_rip = smoothstep_q12(SEA_LEVEL * SCALE - floor_base, 2 * SCALE, 6 * SCALE);
            let floor = floor_base + mix_q12(0, self.bed_ripple_q12(seed, sx, sz) / 3, w_rip);
            h -= mix_q12(0, smooth_pos_q12(h - floor, 2 * SCALE), w);
        }
        (h + SCALE / 2)
            .div_euclid(SCALE)
            .clamp(SURFACE_BOUNDS.0, SURFACE_BOUNDS.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_and_bounded() {
        let t = LayeredTerrain::default();
        for x in (-400..400).step_by(37) {
            for z in (-400..400).step_by(41) {
                let h = t.surface(11, x, z);
                assert_eq!(h, t.surface(11, x, z));
                assert!((4..=230).contains(&h));
            }
        }
    }

    #[test]
    fn neighbouring_columns_never_form_tall_cliffs() {
        let t = LayeredTerrain::default();
        for seed in [1, 2026] {
            let (mut steep, mut total) = (0u32, 0u32);
            for x in (-900..900).step_by(2) {
                for z in (-900..900).step_by(3) {
                    let h = t.surface(seed, x, z);
                    let dx = (t.surface(seed, x + 1, z) - h).abs();
                    let dz = (t.surface(seed, x, z + 1) - h).abs();
                    let d = dx.max(dz);
                    assert!(d <= 12, "seed {seed} ({x},{z}) 落差 {d}");
                    total += 1;
                    steep += u32::from(d >= 5);
                }
            }
            assert!(steep * 40 < total, "seed {seed}: {steep}/{total}");
        }
    }

    #[test]
    fn terrace_risers_are_ramps_and_flats_stay_flat() {
        let t = LayeredTerrain::default();
        let out: Vec<i64> = (0..60).map(|h| t.terraced(h)).collect();
        assert!(out.windows(2).all(|w| w[1] >= w[0] && w[1] - w[0] <= 3));
        assert_eq!((out[6], out[7]), (6, out[8]));
    }

    #[test]
    fn varied_terrain_with_water_and_land() {
        let t = LayeredTerrain::default();
        let hs: Vec<i64> = (0..80)
            .flat_map(|i| (0..80).map(move |j| (i * 25 - 1000, j * 25 - 1000)))
            .map(|(x, z)| t.surface(3, x, z))
            .collect();
        assert!(hs.iter().any(|h| *h < SEA_LEVEL) && hs.iter().any(|h| *h > SEA_LEVEL + 20));
        assert!(*hs.iter().max().unwrap() - *hs.iter().min().unwrap() > 40);
    }

    #[test]
    fn oceans_and_mountain_ranges_exist_but_not_near_the_origin() {
        let t = LayeredTerrain::default();
        for seed in [1, 2, 2026] {
            let (mut deep, mut high) = (0, 0);
            for x in (-1500..1500).step_by(10) {
                for z in (-1500..1500).step_by(10) {
                    let h = t.surface(seed, x, z);
                    deep += i32::from(h < 45);
                    high += i32::from(h > 110);
                }
            }
            assert!(deep > 100 && high > 100, "seed {seed}: {deep}/{high}");
            for x in (-180..=180).step_by(6) {
                for z in (-180..=180).step_by(6) {
                    let h = t.surface(seed, x, z);
                    assert!((40..=125).contains(&h), "seed {seed} ({x},{z}) h={h}");
                }
            }
        }
    }
}
