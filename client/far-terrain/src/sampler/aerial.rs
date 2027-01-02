//! 全高度自然地表色。每列只查询一次高度和生态，不扫描邻列、树冠或三维区块。

use super::{FarTerrain, FLAT_SURFACE, SEA_LEVEL};
use mw_world::Coord;
use mw_worldgen::{biome::Biome, water_tone::water_tone};

type Rgb = [u8; 3];

// 对齐基础地形阶段的雪线，在进入积雪带之前逐渐露出山石。
const SNOW_LINE: Coord = 118;
const SNOW: Rgb = [232, 241, 245];
const GRASS: Rgb = [112, 151, 70];

impl FarTerrain {
    /// 高空瓦片的日间地色（显示编码 RGB）与海面以上高度。
    ///
    /// 第四通道 0 表示海平面开阔水面，海滩和冰面至少记 1。树冠按生态的
    /// 典型林色合入，不绘制具体树木、建筑和玩家改动。
    pub fn aerial(&self, x: Coord, z: Coord) -> [u8; 4] {
        self.aerial_color(x, z, 1, false)
    }

    /// 远景格片中心的地色。粗层只用构造地貌，细层识别高山湖、冰和局部雪线。
    /// 图集高度通道超过 64 格后按平方根压缩，供高空着色器恢复山体坡度。
    pub fn aerial_step(&self, x: Coord, z: Coord, step: Coord) -> [u8; 4] {
        self.aerial_color(x, z, step, true)
    }

    fn aerial_color(&self, x: Coord, z: Coord, step: Coord, packed: bool) -> [u8; 4] {
        if let Some(c) = self.land_sample(x, z, step) {
            let sea = self.sea();
            let color = match c.cover {
                "base:snow" => SNOW,
                "base:ice" => [165, 207, 225],
                "base:grass" => GRASS,
                "base:sand" => [213, 192, 133],
                "base:red_sand" => [188, 102, 63],
                "base:dirt" => [130, 98, 69],
                "base:gravel" => [151, 143, 124],
                "base:limestone" => [188, 187, 168],
                "base:deep_stone" => [88, 86, 91],
                "base:sandstone" => [193, 166, 124],
                "base:moss_stone" => [103, 119, 86],
                _ if c.water => water(Biome::Riverbank, c.level - c.bed),
                _ => [149, 146, 135],
            };
            let [r, g, b] = color;
            let height = if c.water && c.level == sea {
                0
            } else {
                encode_height(c.level - sea, packed)
            };
            return [r, g, b, height];
        }
        if self.flat {
            return solid(GRASS, FLAT_SURFACE, packed);
        }
        let ctx = self.gen.ctx();
        let h = ctx.height.surface(ctx.seed, x, z);
        if h >= SNOW_LINE {
            return solid(SNOW, h, packed);
        }
        let biome = ctx.climate.biome(ctx.seed, x, z);
        if h < SEA_LEVEL {
            if biome == Biome::Tundra {
                return solid([165, 207, 225], SEA_LEVEL, packed);
            }
            let [r, g, b] = water(biome, SEA_LEVEL - h);
            return [r, g, b, 0];
        }
        let color = if h <= SEA_LEVEL + 1 {
            if biome == Biome::Wetland {
                [120, 113, 73]
            } else {
                [213, 192, 133]
            }
        } else {
            upland(biome, h)
        };
        solid(color, h, packed)
    }
}

fn encode_height(h: Coord, packed: bool) -> u8 {
    let code = if packed && h > 64 {
        58 + (36 + (h - 64) * 12).isqrt()
    } else {
        h
    };
    code.clamp(1, 255) as u8
}

fn solid([r, g, b]: Rgb, h: Coord, packed: bool) -> [u8; 4] {
    [r, g, b, encode_height(h - SEA_LEVEL, packed)]
}

fn blend(low: Rgb, high: Rgb, amount: Coord) -> Rgb {
    let t = amount.clamp(0, 32) as u16;
    std::array::from_fn(|i| {
        ((u16::from(low[i]) * (32 - t) + u16::from(high[i]) * t + 16) / 32) as u8
    })
}

// 深水逐渐看不见水底，气候带间的水色差异也随之减弱。
fn water(biome: Biome, depth: Coord) -> Rgb {
    let shelf = match water_tone(biome) {
        1 => [44, 177, 171],
        2 => [64, 126, 122],
        3 => [61, 127, 166],
        _ => [51, 150, 177],
    };
    blend(shelf, [20, 55, 111], depth)
}

fn upland(biome: Biome, h: Coord) -> Rgb {
    use Biome::*;
    let cover = match biome {
        Tundra | SnowRidge => return SNOW,
        Taiga => [47, 88, 65],
        Scrub => [172, 150, 79],
        Meadow => GRASS,
        Highland => [70, 109, 58],
        Riverbank => [91, 137, 77],
        Wetland => [70, 103, 68],
        RedSand => [188, 102, 63],
        SteamForest => [42, 100, 59],
        GravelFlat => [151, 143, 124],
        LavenderHills => [137, 129, 125],
        FlowerPlain => [134, 158, 86],
        Redwood => [62, 98, 68],
        Rainforest => [37, 111, 66],
        Grove => [97, 137, 72],
        BirchForest => [92, 130, 68],
        GoldenWood => [161, 137, 59],
    };
    blend(cover, [151, 147, 139], h - (SNOW_LINE - 32))
}
