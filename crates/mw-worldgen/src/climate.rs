//! 气候到生态的选择：温度、湿度各量化为 0 至 4 档查 5 × 5 表，每格两个生态，
//! 由第三层“变体”噪声二选一。查询坐标带双倍频平滑域扭曲，边界自然蜿蜒且无碎点。

pub use crate::biome::Biome;
use crate::lattice::Layer;
use crate::smooth_noise::{rotated_grad2_q12, value2_q12_subblock, SCALE, SUB_SCALE};

/// 行为温度档，列为湿度档；每格是（主生态，变体生态）。
pub const BIOME_TABLE: [[(Biome, Biome); 5]; 5] = {
    use Biome::*;
    [
        [
            (SnowRidge, SnowRidge),
            (Tundra, Tundra),
            (Taiga, BirchForest),
            (Taiga, Taiga),
            (Wetland, Taiga),
        ],
        [
            (GravelFlat, GoldenWood),
            (Grove, Tundra),
            (BirchForest, Taiga),
            (Redwood, Taiga),
            (Redwood, Wetland),
        ],
        [
            (Grove, Scrub),
            (Meadow, FlowerPlain),
            (Meadow, LavenderHills),
            (Highland, Redwood),
            (Riverbank, Wetland),
        ],
        [
            (Scrub, Grove),
            (FlowerPlain, LavenderHills),
            (Highland, GoldenWood),
            (Riverbank, Meadow),
            (Rainforest, Wetland),
        ],
        [
            (RedSand, RedSand),
            (Scrub, Grove),
            (GravelFlat, FlowerPlain),
            (SteamForest, SteamForest),
            (Rainforest, SteamForest),
        ],
    ]
};

/// 查表得到该生态占用的全部（温度档，湿度档）。
pub fn tiers_of(biome: Biome) -> Vec<(usize, usize)> {
    (0..5)
        .flat_map(|t| (0..5).map(move |h| (t, h)))
        .filter(|(t, h)| {
            let (a, b) = BIOME_TABLE[*t][*h];
            a == biome || b == biome
        })
        .collect()
}

/// 气候来源：温湿度档与生态。必须是种子和坐标的纯函数。
pub trait ClimateSource: Send + Sync {
    /// 该列的（温度档，湿度档）。
    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize);
    /// 气候格点的间距。格点处的温湿度档即格点值，保底据此枚举候选。
    fn node_spacing(&self) -> i64;
    /// 该列是否取表格里的变体生态。
    fn alternate(&self, _seed: i64, _x: i64, _z: i64) -> bool {
        false
    }
    /// 该列的生态。
    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        let (t, h) = self.tiers(seed, x, z);
        let (a, b) = BIOME_TABLE[t][h];
        if a != b && self.alternate(seed, x, z) {
            b
        } else {
            a
        }
    }
}

/// 默认气候：温度、湿度、变体三层格点噪声，加两层坐标抖动。
#[derive(Clone, Debug)]
pub struct LatticeClimate {
    /// 温度。
    pub temperature: Layer,
    /// 湿度。
    pub humidity: Layer,
    /// 变体选择。
    pub variety: Layer,
    /// 边界抖动的大尺度层；采样时另叠加细尺度平滑域扭曲层。
    pub jitter: Layer,
}

impl Default for LatticeClimate {
    fn default() -> Self {
        LatticeClimate {
            temperature: Layer::new(0x201, 384, 1000),
            humidity: Layer::new(0x202, 384, 1000),
            variety: Layer::new(0x203, 320, 1000),
            jitter: Layer::new(0x204, 48, 16),
        }
    }
}

/// 生态边界细尺度平滑扭曲间距与振幅（盐值 `jitter.purpose + 2..=+3`）。
const WARP_FINE_SPACING: i64 = 16;
const WARP_FINE_AMP: i64 = 2;

fn tier(v_q12: i64) -> usize {
    let v = (v_q12 + SCALE / 2).div_euclid(SCALE).clamp(-1000, 1000);
    ((v + 1000) * 5 / 2001) as usize
}

/// 将 Q12 位移（单位：格）换算为 Q4 亚格位移（`16` 亚格/格）。
#[inline]
fn q12_to_sub(v_q12: i64) -> i128 {
    (i128::from(v_q12) * SUB_SCALE + i128::from(SCALE / 2)).div_euclid(i128::from(SCALE))
}

impl LatticeClimate {
    /// 大群系预设：将温湿度与变体格点间距放大 4 倍（边界抖动仍保持自然）。
    pub fn large_biomes() -> Self {
        let mut c = Self::default();
        c.temperature.spacing = c.temperature.spacing.saturating_mul(4);
        c.humidity.spacing = c.humidity.spacing.saturating_mul(4);
        c.variety.spacing = c.variety.spacing.saturating_mul(4);
        c.jitter.spacing = c.jitter.spacing.saturating_mul(4);
        c
    }

    /// 双倍频平滑域扭曲后的 Q4 亚格查询坐标（使用盐值 `0x204..=0x207`）。
    fn warped_subblock(&self, seed: i64, x: i64, z: i64) -> (i128, i128) {
        let l = self.jitter;
        let sx = i128::from(x) * SUB_SCALE;
        let sz = i128::from(z) * SUB_SCALE;
        let cx = rotated_grad2_q12(l.version, seed, l.purpose, l.spacing, l.amp, 1, sx, sz);
        let cz = rotated_grad2_q12(l.version, seed, l.purpose + 1, l.spacing, l.amp, 2, sx, sz);
        let fx = rotated_grad2_q12(
            l.version,
            seed,
            l.purpose + 2,
            WARP_FINE_SPACING,
            WARP_FINE_AMP,
            2,
            sx,
            sz,
        );
        let fz = rotated_grad2_q12(
            l.version,
            seed,
            l.purpose + 3,
            WARP_FINE_SPACING,
            WARP_FINE_AMP,
            3,
            sx,
            sz,
        );
        (sx + q12_to_sub(cx + fx), sz + q12_to_sub(cz + fz))
    }

    #[inline]
    fn sample_smooth(layer: &Layer, seed: i64, sx: i128, sz: i128) -> i64 {
        value2_q12_subblock(
            layer.version,
            seed,
            layer.purpose,
            layer.spacing,
            layer.amp,
            sx,
            sz,
        )
    }
}

impl ClimateSource for LatticeClimate {
    fn node_spacing(&self) -> i64 {
        self.temperature.spacing
    }

    fn tiers(&self, seed: i64, x: i64, z: i64) -> (usize, usize) {
        let (sx, sz) = self.warped_subblock(seed, x, z);
        (
            tier(Self::sample_smooth(&self.temperature, seed, sx, sz)),
            tier(Self::sample_smooth(&self.humidity, seed, sx, sz)),
        )
    }

    fn alternate(&self, seed: i64, x: i64, z: i64) -> bool {
        let (sx, sz) = self.warped_subblock(seed, x, z);
        Self::sample_smooth(&self.variety, seed, sx, sz) > 0
    }

    fn biome(&self, seed: i64, x: i64, z: i64) -> Biome {
        // 抖动只算一次。
        let (sx, sz) = self.warped_subblock(seed, x, z);
        let t = tier(Self::sample_smooth(&self.temperature, seed, sx, sz));
        let h = tier(Self::sample_smooth(&self.humidity, seed, sx, sz));
        let (a, b) = BIOME_TABLE[t][h];
        if a != b && Self::sample_smooth(&self.variety, seed, sx, sz) > 0 {
            b
        } else {
            a
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_biome_occupies_a_cell_and_surfaces_differ() {
        for b in Biome::ALL {
            assert!(!tiers_of(b).is_empty(), "{b:?} 不在表里");
        }
        let mut reg = mw_world::Registry::new();
        let p = crate::palette::Palette::register(&mut reg).unwrap();
        let tops: std::collections::BTreeSet<_> =
            Biome::ALL.iter().map(|b| b.ground(&p).0).collect();
        // 只有温润草原和蒸林共用草方块，靠树种和植物区分。
        assert_eq!(tops.len(), Biome::ALL.len() - 1);
    }

    #[test]
    fn tier_bounds() {
        assert_eq!(tier(-1000 * SCALE), 0);
        assert_eq!(tier(1000 * SCALE), 4);
        assert_eq!(tier(0), 2);
    }

    #[test]
    fn habitable_biomes_cover_most_of_the_land() {
        let c = LatticeClimate::default();
        let mut seen = std::collections::BTreeSet::new();
        let (mut good, mut all) = (0, 0);
        for seed in [1, 5, 2026] {
            for i in 0..120 {
                for j in 0..120 {
                    let b = c.biome(seed, i * 97 - 5800, j * 89 - 5300);
                    seen.insert(b);
                    good += i32::from(b.habitable());
                    all += 1;
                }
            }
        }
        assert!(seen.len() >= 16, "{seen:?}");
        assert!(good * 3 >= all * 2, "宜居只占 {good}/{all}");
    }
}
