//! 从 `palette` 拆出：`from_lookup`、`with_signals`、`with_late_cave` 等。

use super::*;

impl BlockPalette {
    /// 从世界生成基础调色板与宿主查表闭包构造 [`BlockPalette`]。
    ///
    /// 若某个可选扩展方块未注册，将确定性回退到基础调色板中的对应方块。
    pub fn from_lookup(base: &Palette, lookup: impl Fn(&str) -> Option<BlockId>) -> Self {
        let opt = |name: &str, fallback: BlockId| lookup(name).unwrap_or(fallback);
        let cobble = opt("base:cobble", base.stone);
        let planks = opt("base:planks", base.log);
        let glass = opt("base:glass", base.decor.ice);
        let ruin_brick = base.outer.block("ruin_brick").unwrap_or(base.stone);
        let ruin_brick_cracked = base.outer.block("ruin_brick_cracked").unwrap_or(cobble);
        let ruin_floor = base
            .outer
            .block("ruin_floor")
            .unwrap_or(base.decor.deep_stone);
        let ruin_pillar = base
            .outer
            .block("ruin_pillar")
            .unwrap_or(base.decor.deep_stone);
        let ruin_door = base.outer.block("ruin_door_t1").unwrap_or(planks);
        let ruin_marker = base
            .outer
            .block("ruin_marker")
            .or_else(|| lookup("base:ruin_marker"))
            .unwrap_or(ruin_brick_cracked);
        let lantern = opt("base:lantern", ruin_door);
        let torch = opt("base:torch_floor", lantern);
        let fence = opt("base:fence_wood", base.log);
        let campfire = opt("base:campfire", lantern);
        let bell = opt("base:bronze_bell", lantern);
        let workbench = opt("base:workbench", planks);
        let furnace = opt("base:furnace", cobble);
        let chest = opt("base:chest", planks);
        let sealed_chest = base.outer.block("ruin_sealed_chest").unwrap_or(chest);
        let sealed_archive = base
            .outer
            .block("ruin_sealed_archive")
            .unwrap_or(base.decor.deep_stone);
        let snow_layer = opt("base:snow_layer", base.snow);
        let env = WeatherMats::from_lookup(base, &lookup);
        let huts = crate::hut_mats::HutMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let towers =
            crate::tower_mats::TowerMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let villages = crate::village_mats::VillageMats::from_lookup(
            base,
            cobble,
            huts.bed,
            huts.cloth_white,
            &lookup,
        );
        let dungeons =
            crate::dungeon_mats::DungeonMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let wonders =
            crate::wonder_mats::WonderMats::from_lookup(base, cobble, planks, lantern, &lookup);
        let themes = build_themes(base, cobble, planks, lantern, torch, campfire);
        Self {
            air: base.air,
            stone: base.stone,
            cobble,
            planks,
            glass,
            lantern,
            torch,
            fence,
            campfire,
            bell,
            workbench,
            furnace,
            chest,
            sealed_chest,
            sealed_archive,
            snow_layer,
            signals: None,
            late_cave: None,
            env,
            huts,
            towers,
            villages,
            dungeons,
            wonders,
            themes,
            ruin_brick,
            ruin_brick_cracked,
            ruin_floor,
            ruin_pillar,
            ruin_door,
            ruin_marker,
        }
    }

    /// 注入可选 `mw-circuit` 信号元件调色板。
    pub fn with_signals(mut self, signals: SignalPalette) -> Self {
        self.signals = Some(signals);
        self
    }

    /// 注入可选 `late_terrain` 洞穴叠加方块表。
    pub fn with_late_cave(mut self, late: LateCavePalette) -> Self {
        self.late_cave = Some(late);
        self
    }

    /// 取得地下潮湿面苔藓方块（注入 `cave_moss` 时优先叠加）。
    pub fn damp_underground_moss(&self, biome: Biome) -> BlockId {
        self.late_cave
            .and_then(|c| c.cave_moss)
            .unwrap_or_else(|| self.theme(biome).moss)
    }

    /// 取得地下点缀植物（无 `late_terrain` 注入时纯底座回退）。
    pub fn underground_flora(&self, hash: u64) -> BlockId {
        match below(hash, 3) {
            0 => self
                .late_cave
                .and_then(|c| c.glow_mushroom)
                .unwrap_or(self.env.glow_fern),
            1 => self
                .late_cave
                .and_then(|c| c.cave_crystal)
                .unwrap_or(self.env.deep_glow_lichen),
            _ => self.env.spore_bulb,
        }
    }

    /// 取得指定生态对应的主题映射。
    pub fn theme(&self, biome: Biome) -> BiomeTheme {
        let idx = Biome::ALL.iter().position(|&b| b == biome).unwrap_or(0);
        self.themes[idx]
    }

    /// 将语义材质令牌解析为实际方块编号。
    pub fn resolve(&self, biome: Biome, token: MatToken) -> BlockId {
        let t = self.theme(biome);
        match token {
            MatToken::Air => self.air,
            MatToken::WallPrimary => t.wall_primary,
            MatToken::WallAccent => t.wall_accent,
            MatToken::Floor => t.floor,
            MatToken::Roof => t.roof,
            MatToken::Pillar => t.pillar,
            MatToken::Beam => t.beam,
            MatToken::Stair => t.wall_accent,
            MatToken::Slab => t.floor,
            MatToken::Fence => self.fence,
            MatToken::Window => self.glass,
            MatToken::Light => t.light,
            MatToken::Trim => t.wall_accent,
            MatToken::Rubble => t.rubble,
            MatToken::Moss => self.late_cave.and_then(|c| c.cave_moss).unwrap_or(t.moss),
            MatToken::DockPlank => self.planks,
            MatToken::DoorSeal => self.ruin_door,
        }
    }
}
