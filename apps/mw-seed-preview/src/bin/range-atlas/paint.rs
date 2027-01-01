//! 光照只改变色彩，不扩大河流宽度或改变采样点的身份。
use super::{Biome, Options, Sample, Water};

type Rgb = [u8; 3];

#[derive(Clone, Copy)]
pub enum Layer {
    Height,
    Waterways,
    Biomes,
    Snow,
}

pub const LAYERS: [(Layer, &str, &str); 4] = [
    (Layer::Height, "altitude.png", "地势"),
    (Layer::Waterways, "water.png", "河湖水网"),
    (Layer::Biomes, "biomes.png", "生物群系"),
    (Layer::Snow, "snow.png", "雪线"),
];

pub fn biome(b: Biome) -> Rgb {
    use Biome::*;
    match b {
        Tundra => [162, 198, 202],
        Taiga => [44, 105, 102],
        Scrub => [213, 190, 100],
        Meadow => [165, 198, 105],
        Highland => [130, 148, 108],
        Riverbank => [224, 203, 141],
        Wetland => [68, 163, 148],
        RedSand => [200, 104, 65],
        SteamForest => [68, 108, 50],
        SnowRidge => [242, 250, 255],
        GravelFlat => [157, 150, 142],
        LavenderHills => [174, 136, 197],
        FlowerPlain => [238, 161, 152],
        Redwood => [148, 82, 65],
        Rainforest => [11, 83, 64],
        Grove => [113, 186, 71],
        BirchForest => [96, 153, 94],
        GoldenWood => [247, 170, 40],
    }
}

fn blend(a: Rgb, b: Rgb, t: f64) -> Rgb {
    std::array::from_fn(|i| (a[i] as f64 * (1. - t) + b[i] as f64 * t).round() as u8)
}

fn relief(h: f64) -> Rgb {
    let steps = [
        (0., [197, 201, 129]),
        (24., [136, 181, 105]),
        (110., [83, 140, 94]),
        (240., [141, 154, 100]),
        (410., [197, 170, 111]),
        (590., [166, 122, 91]),
        (790., [142, 134, 133]),
        (1000., [248, 247, 238]),
    ];
    for pair in steps.windows(2) {
        let (lo, a) = pair[0];
        let (hi, b) = pair[1];
        if h <= hi {
            return blend(a, b, ((h - lo) / (hi - lo)).clamp(0., 1.));
        }
    }
    [248, 247, 238]
}

fn shade(opt: &Options, cells: &[Sample], i: usize) -> f64 {
    let s = opt.side;
    let rise = |a: usize, b: usize| (cells[b].bed - cells[a].bed) as f64 / (2. * opt.step as f64);
    let east = if i % s == 0 || i % s == s - 1 {
        0.
    } else {
        rise(i - 1, i + 1)
    };
    let south = if i < s || i + s >= cells.len() {
        0.
    } else {
        rise(i - s, i + s)
    };
    // 西北侧斜光。坡向决定亮度，以柔和的环境光保留背坡纹理。
    (east + south) / (0.29 + east * east + south * south).sqrt()
}

pub fn pixel(opt: &Options, cells: &[Sample], layer: Layer, i: usize) -> Rgb {
    let c = &cells[i];
    let h = (c.bed - opt.def.sea) as f64;
    if c.water != Water::Dry {
        if matches!(layer, Layer::Snow) && c.ice {
            return [124, 228, 249];
        }
        return match (layer, c.water) {
            (Layer::Waterways, Water::River) => [6, 71, 177],
            (Layer::Waterways, Water::Lake) => [0, 166, 179],
            (_, Water::River) => [51, 156, 229],
            (_, Water::Lake) => [45, 189, 197],
            (Layer::Height, _) => blend(
                [113, 200, 207],
                [19, 61, 95],
                (-h / 56.).clamp(0., 1.).sqrt(),
            ),
            _ => [33, 68, 92],
        };
    }
    let (base, contrast) = match layer {
        Layer::Height => (relief(h), 0.27),
        Layer::Waterways => (
            blend([241, 236, 213], [157, 152, 131], (h / 1100.).clamp(0., 1.)),
            0.14,
        ),
        Layer::Biomes => (biome(c.biome), 0.065),
        Layer::Snow if c.snow => ([240, 249, 255], 0.16),
        Layer::Snow => (
            blend([101, 135, 113], [136, 95, 73], (h / 400.).clamp(0., 1.)),
            0.22,
        ),
    };
    let light = 1. + contrast * shade(opt, cells, i);
    base.map(|v| (v as f64 * light).round().clamp(0., 255.) as u8)
}
