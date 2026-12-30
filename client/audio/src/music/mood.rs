//! 背景配乐情绪/场景分类与优先级解析规则。

/// 背景配乐情绪/场景分类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MusicMood {
    /// 主菜单配乐。
    MainMenu,
    /// 白天常规地表。
    Day,
    /// 夜晚常规地表。
    Night,
    /// 冻原与雪脊冰原。
    Tundra,
    /// 赤砂漠、干草原与砾滩。
    Desert,
    /// 各类森林与丘陵。
    Forest,
    /// 湿地与河谷。
    Wetland,
    /// 水下。
    Underwater,
    /// 炽隙维度。
    CinderRift,
    /// 终境或圣殿维度。
    EndRealm,
    /// 首领战。
    Boss,
}

impl MusicMood {
    /// 全部配乐分类，顺序稳定。
    pub const ALL: [Self; 11] = [
        Self::MainMenu,
        Self::Day,
        Self::Night,
        Self::Tundra,
        Self::Desert,
        Self::Forest,
        Self::Wetland,
        Self::Underwater,
        Self::CinderRift,
        Self::EndRealm,
        Self::Boss,
    ];

    /// 资源表与合成器使用的短键名，如 `music.tundra`。
    pub const fn key(self) -> &'static str {
        match self {
            Self::MainMenu => "music.menu",
            Self::Day => "music.day",
            Self::Night => "music.night",
            Self::Tundra => "music.tundra",
            Self::Desert => "music.desert",
            Self::Forest => "music.forest",
            Self::Wetland => "music.wetland",
            Self::Underwater => "music.underwater",
            Self::CinderRift => "music.cinder_rift",
            Self::EndRealm => "music.end_realm",
            Self::Boss => "music.boss",
        }
    }

    /// 规范化命名空间音效 ID。
    pub fn id(self) -> String {
        format!("base:{}", self.key())
    }

    /// 面向玩家的中文名。
    pub const fn name_zh(self) -> &'static str {
        match self {
            Self::MainMenu => "配乐（主菜单）",
            Self::Day => "配乐（白昼）",
            Self::Night => "配乐（静夜）",
            Self::Tundra => "配乐（冰原）",
            Self::Desert => "配乐（荒漠）",
            Self::Forest => "配乐（林地）",
            Self::Wetland => "配乐（水乡）",
            Self::Underwater => "配乐（水下）",
            Self::CinderRift => "配乐（炽隙）",
            Self::EndRealm => "配乐（终境）",
            Self::Boss => "配乐（首领战）",
        }
    }

    /// 单段原创合成乐句时长（毫秒）。
    pub const fn phrase_ms(self) -> u32 {
        match self {
            Self::MainMenu => 6_000,
            Self::Boss => 4_000,
            Self::Underwater | Self::EndRealm => 5_500,
            _ => 5_000,
        }
    }

    /// 按当前场景快照优先级解析目标配乐分类。
    pub fn resolve(
        in_menu: bool,
        underwater: bool,
        is_night: bool,
        dimension_slug: &str,
        biome_id: Option<&str>,
        boss_active: bool,
    ) -> Self {
        if in_menu {
            return Self::MainMenu;
        }
        if boss_active {
            return Self::Boss;
        }
        if underwater {
            return Self::Underwater;
        }
        let dim = dimension_slug.to_ascii_lowercase();
        if dim.contains("cinder") || dim.contains("rift") {
            return Self::CinderRift;
        }
        if dim.contains("end") || dim.contains("sanctum") || dim.contains("void") {
            return Self::EndRealm;
        }
        if let Some(biome) = biome_id {
            match biome {
                "tundra" | "snow_ridge" => return Self::Tundra,
                "red_sand" | "scrub" | "gravel_flat" => return Self::Desert,
                "wetland" | "riverbank" => return Self::Wetland,
                "taiga" | "redwood" | "rainforest" | "birch_forest" | "golden_wood"
                | "steam_forest" | "grove" | "lavender_hills" | "highland" => return Self::Forest,
                _ => {}
            }
        }
        if is_night {
            Self::Night
        } else {
            Self::Day
        }
    }
}
