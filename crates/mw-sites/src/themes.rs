//! 语义材质令牌、18 种生态族群主题表及风化/安全方块集合。

use mw_world::BlockId;
use mw_worldgen::biome::Biome;
use mw_worldgen::decor::Flora;
use mw_worldgen::land::Species;
use mw_worldgen::palette::Palette;

/// 语义材质令牌，用于解耦结构几何与生态方块选择。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatToken {
    /// 空气（开挖或室内空腔）。
    Air,
    /// 主墙体。
    WallPrimary,
    /// 强调墙体或腰线。
    WallAccent,
    /// 地面与楼板。
    Floor,
    /// 屋顶。
    Roof,
    /// 立柱。
    Pillar,
    /// 梁木。
    Beam,
    /// 楼梯占位块。
    Stair,
    /// 半砖占位块。
    Slab,
    /// 栅栏或栏杆。
    Fence,
    /// 窗户。
    Window,
    /// 照明。
    Light,
    /// 装饰饰边。
    Trim,
    /// 碎石。
    Rubble,
    /// 苔藓与侵蚀石面。
    Moss,
    /// 码头或栈道木板。
    DockPlank,
    /// 遗迹封门或核心装饰块。
    DoorSeal,
}

/// 单个生态族群对应的完整语义材质方块映射。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BiomeTheme {
    /// 主墙。
    pub wall_primary: BlockId,
    /// 强调墙。
    pub wall_accent: BlockId,
    /// 地板。
    pub floor: BlockId,
    /// 屋顶。
    pub roof: BlockId,
    /// 立柱。
    pub pillar: BlockId,
    /// 梁木。
    pub beam: BlockId,
    /// 照明。
    pub light: BlockId,
    /// 风化苔石。
    pub moss: BlockId,
    /// 碎石。
    pub rubble: BlockId,
}

/// 风化（Pass E）、地基与安全兜底（Pass F）使用的底座方块表与保护清单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherBlocks {
    /// 砂（重力块）。
    pub sand: BlockId,
    /// 红砂（重力块）。
    pub red_sand: BlockId,
    /// 砾石（重力块）。
    pub gravel: BlockId,
    /// 砂岩（砂/红砂转固目标）。
    pub sandstone: BlockId,
    /// 基础石材（砾石转固目标）。
    pub stone: BlockId,
    /// 石灰岩。
    pub limestone: BlockId,
    /// 深层岩（抗冻墩与烟熏替代）。
    pub deep_stone: BlockId,
    /// 冷却玄武岩（灼痕）。
    pub cooled_basalt: BlockId,
    /// 煤块（灰烬斑）。
    pub coal_block: BlockId,
    /// 苔石。
    pub moss_stone: BlockId,
    /// 垂藤。
    pub leaf_vine: BlockId,
    /// 蕨。
    pub fern: BlockId,
    /// 高草。
    pub tall_grass: BlockId,
    /// 发光蕨。
    pub glow_fern: BlockId,
    /// 孢子球。
    pub spore_bulb: BlockId,
    /// 深地发光地衣。
    pub deep_glow_lichen: BlockId,
    /// 原木（穿顶根系与桩基）。
    pub log: BlockId,
    /// 木梯（码头与路径保底）。
    pub ladder: BlockId,
    /// 水源。
    pub water: BlockId,
    /// 熔岩源。
    pub lava: BlockId,
    /// 5 个不可破坏契约方块编号（未注册时以 `sealed_chest` 等占位）。
    pub unbreakable: [BlockId; 5],
}

impl WeatherBlocks {
    /// 判断方块编号是否属于不可破坏契约方块（风化与安全 pass 严禁修改）。
    pub fn is_unbreakable(&self, id: BlockId) -> bool {
        self.unbreakable.contains(&id)
    }

    /// 若方块为非陷阱区需要转固的重力方块，返回对应实心石块编号。
    pub fn falling_replacement(&self, id: BlockId) -> Option<BlockId> {
        if id == self.sand || id == self.red_sand {
            Some(self.sandstone)
        } else if id == self.gravel {
            Some(self.stone)
        } else {
            None
        }
    }

    /// 判断方块是否为水或熔岩源。
    pub fn is_fluid(&self, id: BlockId) -> bool {
        id == self.water || id == self.lava
    }
}

/// 构造风化与安全方块表。
pub(crate) fn build_weather_blocks(
    base: &Palette,
    coal_block: BlockId,
    ladder: BlockId,
    sealed_chest: BlockId,
    sealed_archive: BlockId,
) -> WeatherBlocks {
    let deep_glow_lichen = base
        .outer
        .block("specialty_deep_glow_lichen")
        .unwrap_or_else(|| base.decor.flora(Flora::GlowFern));
    let seal = base.outer.block("realm_seal_stone").unwrap_or(base.bedrock);
    let gate_frame = base.outer.block("realm_gate_frame").unwrap_or(base.bedrock);
    let gate_core = base.outer.block("realm_gate_core").unwrap_or(base.bedrock);
    WeatherBlocks {
        sand: base.sand,
        red_sand: base.red_sand,
        gravel: base.gravel,
        sandstone: base.decor.sandstone,
        stone: base.stone,
        limestone: base.decor.limestone,
        deep_stone: base.decor.deep_stone,
        cooled_basalt: base.lava.basalt,
        coal_block,
        moss_stone: base.decor.moss_stone,
        leaf_vine: base.decor.flora(Flora::Vine),
        fern: base.decor.flora(Flora::Fern),
        tall_grass: base.decor.flora(Flora::TallGrass),
        glow_fern: base.decor.flora(Flora::GlowFern),
        spore_bulb: base.decor.flora(Flora::SporeBulb),
        deep_glow_lichen,
        log: base.log,
        ladder,
        water: base.water,
        lava: base.lava.source,
        unbreakable: [seal, gate_frame, gate_core, sealed_chest, sealed_archive],
    }
}

/// 根据底座调色板与常用建筑块构造 18 种生态主题表（顺序同 `Biome::ALL`）。
pub(crate) fn build_themes(
    base: &Palette,
    cobble: BlockId,
    planks: BlockId,
    lantern: BlockId,
    torch: BlockId,
    campfire: BlockId,
) -> [BiomeTheme; 18] {
    let (log_birch, _) = base.land.wood(Species::Birch, (base.log, base.leaves));
    let (log_pine, _) = base.land.wood(Species::Pine, (base.log, base.leaves));
    let (log_steam, _) = base.land.wood(Species::Steam, (base.log, base.leaves));
    let (log_redwood, _) = base.land.wood(Species::Redwood, (base.log, base.leaves));
    let temperate = BiomeTheme {
        wall_primary: cobble,
        wall_accent: base.decor.limestone,
        floor: planks,
        roof: planks,
        pillar: log_birch,
        beam: base.log,
        light: lantern,
        moss: base.decor.moss_stone,
        rubble: cobble,
    };
    let boreal = BiomeTheme {
        wall_primary: cobble,
        wall_accent: base.decor.deep_stone,
        floor: planks,
        roof: log_pine,
        pillar: log_pine,
        beam: log_pine,
        light: campfire,
        moss: base.snow,
        rubble: base.stone,
    };
    let tundra = BiomeTheme {
        wall_primary: base.decor.permafrost,
        wall_accent: base.decor.deep_stone,
        floor: base.decor.deep_stone,
        roof: base.decor.ice,
        pillar: log_pine,
        beam: log_pine,
        light: lantern,
        moss: base.snow,
        rubble: base.decor.permafrost,
    };
    let arid = BiomeTheme {
        wall_primary: base.decor.sandstone,
        wall_accent: base.decor.clay,
        floor: base.decor.sandstone,
        roof: base.red_sand,
        pillar: base.log,
        beam: base.log,
        light: torch,
        moss: base.sand,
        rubble: base.decor.sandstone,
    };
    let humid = BiomeTheme {
        wall_primary: base.decor.moss_stone,
        wall_accent: cobble,
        floor: planks,
        roof: log_steam,
        pillar: log_steam,
        beam: base.log,
        light: base.decor.flora(Flora::GlowFern),
        moss: base.decor.moss_stone,
        rubble: base.decor.silt,
    };
    let highland = BiomeTheme {
        wall_primary: base.decor.limestone,
        wall_accent: base.stone,
        floor: planks,
        roof: log_redwood,
        pillar: log_redwood,
        beam: log_birch,
        light: lantern,
        moss: base.decor.moss_stone,
        rubble: base.stone,
    };
    Biome::ALL.map(|b| match b {
        Biome::Meadow | Biome::FlowerPlain | Biome::BirchForest | Biome::Grove => temperate,
        Biome::Taiga | Biome::SnowRidge => boreal,
        Biome::Tundra => tundra,
        Biome::Scrub | Biome::RedSand => arid,
        Biome::Wetland | Biome::Riverbank | Biome::Rainforest | Biome::SteamForest => humid,
        Biome::Highland
        | Biome::LavenderHills
        | Biome::Redwood
        | Biome::GoldenWood
        | Biome::GravelFlat => highland,
    })
}
