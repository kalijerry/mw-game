//! 炽隙维度五大生态群系目录、温湿度参数筛选与地表材质主题。

use mw_world::Coord;

/// 炽隙维度五类基础生态群系。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CinderBiome {
    /// 炽隙荒原。
    Wastes,
    /// 绯红菌林。
    CrimsonGrove,
    /// 诡异菌林。
    WarpedGrove,
    /// 魂沙谷。
    SoulValley,
    /// 玄武岩三角洲。
    BasaltDelta,
}

/// 群系温湿度与异常度目标参数（单位：千分比）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderBiomeClimate {
    /// 目标温度千分比。
    pub temp_permille: i16,
    /// 目标湿度千分比。
    pub humidity_permille: i16,
    /// 目标异常度千分比。
    pub weirdness_permille: i16,
    /// 典型地表最低 Y 坐标。
    pub surface_y_min: Coord,
    /// 典型地表最高 Y 坐标。
    pub surface_y_max: Coord,
}

/// 群系地表/地下材质与环境特性主题。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CinderBiomeTheme {
    /// 表层方块 ID。
    pub ground_block: &'static str,
    /// 次表层方块 ID。
    pub sub_block: &'static str,
    /// 代表性地表植被或地物方块 ID。
    pub flora_block: &'static str,
    /// 代表性发光方块 ID。
    pub light_block: &'static str,
    /// 点缀方块 ID。
    pub accent_block: &'static str,
    /// 耐火木料方块 ID（若该群系产出）。
    pub fire_proof_wood: Option<&'static str>,
    /// 是否飘散灰烬粒子。
    pub has_ash_particles: bool,
    /// 地表是否减缓行走速度。
    pub slows_movement: bool,
}

const BIOME_SLUGS: [&str; 5] = [
    "cinder_wastes",
    "crimson_fungal_grove",
    "warped_fungal_grove",
    "soul_sand_valley",
    "basalt_delta",
];

const BIOME_CLIMATES: [(i16, i16, i16, Coord, Coord); 5] = [
    (400, 0, 0, 32, 96),
    (550, 450, 200, 36, 100),
    (-350, 600, -200, 36, 100),
    (-200, -500, 300, 32, 88),
    (-500, -150, -550, 32, 112),
];

const fn btheme(
    blocks: [&'static str; 5],
    wood: Option<&'static str>,
    has_ash_particles: bool,
    slows_movement: bool,
) -> CinderBiomeTheme {
    let [ground_block, sub_block, flora_block, light_block, accent_block] = blocks;
    CinderBiomeTheme {
        ground_block,
        sub_block,
        flora_block,
        light_block,
        accent_block,
        fire_proof_wood: wood,
        has_ash_particles,
        slows_movement,
    }
}

const BIOME_THEMES: [CinderBiomeTheme; 5] = [
    btheme(
        [
            "base:cinder_rock",
            "base:cinder_rock",
            "base:dry_ember_shrub",
            "base:glow_mineral",
            "base:magma_block",
        ],
        None,
        false,
        false,
    ),
    btheme(
        [
            "base:crimson_cap_turf",
            "base:cinder_rock",
            "base:crimson_vine",
            "base:shroomlight",
            "base:crimson_hyphae",
        ],
        Some("base:crimson_stem"),
        false,
        false,
    ),
    btheme(
        [
            "base:warped_cap_turf",
            "base:cinder_rock",
            "base:warped_vine",
            "base:shroomlight",
            "base:warped_hyphae",
        ],
        Some("base:warped_stem"),
        false,
        false,
    ),
    btheme(
        [
            "base:soul_sand",
            "base:soul_soil",
            "base:fossil_bone_block",
            "base:soul_flame",
            "base:soul_soil",
        ],
        None,
        true,
        true,
    ),
    btheme(
        [
            "base:basalt",
            "base:blackstone",
            "base:basalt_pillar",
            "base:magma_block",
            "base:blackstone",
        ],
        None,
        true,
        false,
    ),
];

impl CinderBiome {
    /// 全部 5 类炽隙生态群系的固定顺序列表。
    pub const ALL: [Self; 5] = [
        Self::Wastes,
        Self::CrimsonGrove,
        Self::WarpedGrove,
        Self::SoulValley,
        Self::BasaltDelta,
    ];

    /// 返回群系的稳定英文短名。
    pub const fn slug(self) -> &'static str {
        BIOME_SLUGS[self as usize]
    }

    /// 按英文短名解析群系（忽略首尾空白与大小写）。
    pub fn from_slug(slug: &str) -> Option<Self> {
        let key = slug.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|b| b.slug() == key)
    }

    /// 返回该群系的温湿度、异常度与高度带参数。
    pub const fn climate(self) -> CinderBiomeClimate {
        let (temp_permille, humidity_permille, weirdness_permille, surface_y_min, surface_y_max) =
            BIOME_CLIMATES[self as usize];
        CinderBiomeClimate {
            temp_permille,
            humidity_permille,
            weirdness_permille,
            surface_y_min,
            surface_y_max,
        }
    }

    /// 返回该群系的材质与环境特性主题。
    pub const fn theme(self) -> CinderBiomeTheme {
        BIOME_THEMES[self as usize]
    }
}

/// 根据温度、湿度与异常度（千分比）确定性筛选最近的炽隙群系。
pub fn select_cinder_biome(t: i16, h: i16, w: i16) -> CinderBiome {
    CinderBiome::ALL
        .into_iter()
        .min_by_key(|b| {
            let c = b.climate();
            let dt = i64::from(t) - i64::from(c.temp_permille);
            let dh = i64::from(h) - i64::from(c.humidity_permille);
            let dw = i64::from(w) - i64::from(c.weirdness_permille);
            dt * dt + dh * dh + dw * dw
        })
        .unwrap_or(CinderBiome::Wastes)
}
