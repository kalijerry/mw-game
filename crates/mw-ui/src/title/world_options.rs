//! 新建世界页的世界选项模型（与 `mw_cheats::WorldOptions` 文本格式严格一致）。

/// 建档初始游戏模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CreateModeChoice {
    #[default]
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl CreateModeChoice {
    pub const ALL: [Self; 4] = [
        Self::Survival,
        Self::Creative,
        Self::Adventure,
        Self::Spectator,
    ];
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Survival => "ui.title.mode_survival",
            Self::Creative => "ui.title.mode_creative",
            Self::Adventure => "ui.title.mode_adventure",
            Self::Spectator => "ui.title.mode_spectator",
        }
    }
}

/// 建档世界难度。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DifficultyChoice {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl DifficultyChoice {
    pub const ALL: [Self; 4] = [Self::Peaceful, Self::Easy, Self::Normal, Self::Hard];
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Peaceful => "peaceful",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Peaceful => "ui.title.difficulty_peaceful",
            Self::Easy => "ui.title.difficulty_easy",
            Self::Normal => "ui.title.difficulty_normal",
            Self::Hard => "ui.title.difficulty_hard",
        }
    }
}

/// 建档世界生成预设。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorldPresetChoice {
    #[default]
    Standard,
    Flat,
    LargeBiomes,
    Amplified,
    SingleBiome,
}

impl WorldPresetChoice {
    pub const ALL: [Self; 5] = [
        Self::Standard,
        Self::Flat,
        Self::LargeBiomes,
        Self::Amplified,
        Self::SingleBiome,
    ];
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Flat => "flat",
            Self::LargeBiomes => "large_biomes",
            Self::Amplified => "amplified",
            Self::SingleBiome => "single_biome",
        }
    }
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::Standard => "ui.title.preset_standard",
            Self::Flat => "ui.title.preset_flat",
            Self::LargeBiomes => "ui.title.preset_large_biomes",
            Self::Amplified => "ui.title.preset_amplified",
            Self::SingleBiome => "ui.title.preset_single_biome",
        }
    }
}

/// 可选的单一群系生态短名（与 `mw_worldgen::Biome::slug` 一一对应）。
pub const BIOME_SLUGS: [&str; 18] = [
    "meadow",
    "highland",
    "riverbank",
    "wetland",
    "taiga",
    "birch_forest",
    "golden_wood",
    "redwood",
    "rainforest",
    "grove",
    "lavender_hills",
    "flower_plain",
    "scrub",
    "red_sand",
    "steam_forest",
    "tundra",
    "snow_ridge",
    "gravel_flat",
];

/// 可自定义层厚的超平坦基础四层（基岩、石头、泥土、草皮）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatLayersSelection {
    pub bedrock: u16,
    pub stone: u16,
    pub dirt: u16,
    pub grass: u16,
}

impl Default for FlatLayersSelection {
    fn default() -> Self {
        Self {
            bedrock: 1,
            stone: 60,
            dirt: 3,
            grass: 1,
        }
    }
}

impl FlatLayersSelection {
    /// 总层厚（格）。
    #[must_use]
    pub const fn total(self) -> u16 {
        self.bedrock + self.stone + self.dirt + self.grass
    }

    /// 按层编号调整厚度并保证总高处于 `4..=256`。
    pub fn adjust(&mut self, idx: usize, delta: i16) {
        let total = self.total();
        let cur = match idx {
            0 => &mut self.bedrock,
            1 => &mut self.stone,
            2 => &mut self.dirt,
            _ => &mut self.grass,
        };
        let others = total.saturating_sub(*cur);
        let max_here = 256u16.saturating_sub(others).max(1);
        let step = delta.unsigned_abs();
        *cur = if delta < 0 {
            cur.saturating_sub(step).max(1)
        } else {
            cur.saturating_add(step).min(max_here)
        };
    }

    /// 编码为 `mw_cheats::encode_flat_layers` 格式。
    #[must_use]
    pub fn encode(self) -> String {
        format!(
            "bedrock*{},stone*{},dirt*{},grass*{}",
            self.bedrock, self.stone, self.dirt, self.grass
        )
    }
}

/// 建档页的世界选项状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorldOptionsSelection {
    pub mode: CreateModeChoice,
    pub difficulty: DifficultyChoice,
    pub hardcore: bool,
    pub bonus_chest: bool,
    pub preset: WorldPresetChoice,
    /// 选中的地形包预设，不保留显示下标或本地化文字。
    pub landscape: Option<super::LandscapeSelection>,
    pub flat_layers: FlatLayersSelection,
    pub single_biome_idx: usize,
}

impl Default for WorldOptionsSelection {
    fn default() -> Self {
        Self {
            mode: CreateModeChoice::Survival,
            difficulty: DifficultyChoice::Normal,
            hardcore: false,
            bonus_chest: false,
            preset: WorldPresetChoice::Standard,
            landscape: None,
            flat_layers: FlatLayersSelection::default(),
            single_biome_idx: 0,
        }
    }
}

impl WorldOptionsSelection {
    /// 是否仍为全默认取值。
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// 切换极限硬核开关；开启时锁定困难难度与生存模式。
    pub fn set_hardcore(&mut self, on: bool) {
        self.hardcore = on;
        if on {
            self.difficulty = DifficultyChoice::Hard;
            self.mode = CreateModeChoice::Survival;
        }
    }

    /// 设置难度；极限模式下拒绝修改。
    pub fn set_difficulty(&mut self, diff: DifficultyChoice) {
        if !self.hardcore {
            self.difficulty = diff;
        }
    }

    /// 设置初始模式；极限模式下锁定为生存模式。
    pub fn set_mode(&mut self, mode: CreateModeChoice) {
        if !self.hardcore {
            self.mode = mode;
        }
    }

    /// 当前选中的单一群系短名。
    #[must_use]
    pub fn biome_slug(&self) -> &'static str {
        BIOME_SLUGS[self.single_biome_idx.min(BIOME_SLUGS.len() - 1)]
    }

    /// 编码为与 `mw_cheats::WorldOptions::decode_text` 严格兼容的文本。
    #[must_use]
    pub fn encode_text(&self) -> String {
        let diff = if self.hardcore {
            DifficultyChoice::Hard
        } else {
            self.difficulty
        };
        let mode = if self.hardcore {
            CreateModeChoice::Survival
        } else {
            self.mode
        };
        let mut text = format!(
            "difficulty={};hardcore={};mode={};bonus_chest={};bonus_placed=0;preset={};flat={};biome={}",
            diff.word(), u8::from(self.hardcore), mode.word(), u8::from(self.bonus_chest),
            self.preset.word(), self.flat_layers.encode(), self.biome_slug(),
        );
        if let Some(selected) = &self.landscape {
            text.push_str(&format!(
                ";landscape={};landscape_digest={:016x}",
                selected.id, selected.digest
            ));
        }
        text
    }
}
