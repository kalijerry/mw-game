//! 创造和调试指令的语法、取值范围与规则，单机与服务端共用。
//!
//! 客户端用 [`Cheat::line`] 把指令写成一行发给服务端，服务端用 [`Cheat::parse`] 读回来；
//! 执行成功的回执是一行 [`Done`]，客户端据此改本地手感、显示本地语言的结果。
//! 本包不认世界、背包和网络，谁能用由宿主判断。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

pub mod bulk_cmd;
mod coords;
pub mod creator_blocks;
pub mod datapack;
mod done;
/// `/execute` 逻辑链求值框架与预算保护。
pub mod exec_chain;
/// `/function` 批量函数调度与 `/schedule` 游戏刻延迟队列。
pub mod func_sched;
mod gamerule;
mod hud_cmd;
mod parse;
pub mod scoreboard;
mod selector;
pub mod server_ops;
mod teams;
mod world_opts;
#[cfg(test)]
mod world_opts_tests;

pub use coords::{CommandPos, CoordAxis, CoordError, ExecFrame};
pub use done::Done;
pub use gamerule::{
    find_rule, rule_names, rules_in_group, Gamerules, RuleGroup, RuleKind, RuleSpec, RuleValue,
    GAMERULES_DOMAIN, GAMERULES_META_KEY, RULE_SPECS,
};
pub use hud_cmd::{
    BossBar, BossBarColor, BossBarRegistry, BossBarStyle, HudCmdError, TitlePhase, TitleState,
    TitleTimes, DEFAULT_ACTIONBAR_TICKS, MAX_BOSSBAR_ID_LEN,
};
pub use scoreboard::{
    DisplaySlot, Objective, ObjectiveCriterion, ScoreEntry, Scoreboard, ScoreboardError,
    MAX_SCORE_NAME_LEN,
};
pub use selector::{
    EntitySnapshot, RangeBound, ScoreFilter, SelectorArgs, SelectorContext, SelectorError,
    SelectorKind, SelectorSort, StringFilter, TargetSelector,
};
pub use teams::{CollisionRule, TeamColor, TeamError, TeamInfo, TeamRegistry, MAX_TEAM_NAME_LEN};
pub use world_opts::{
    decode_fallen_players, decode_flat_layers, default_flat_layers, encode_fallen_players,
    encode_flat_layers, validate_flat_layers, FlatLayer, LandscapeSelection, WorldOptions,
    WorldPresetKind, AMPLIFIED_PRESET, FLAT_PRESET_PREFIX, FLAT_PRESET_WORD,
    HARDCORE_FALLEN_DOMAIN, LARGE_BIOMES_PRESET, MAX_FLAT_HEIGHT, MAX_FLAT_LAYERS,
    SINGLE_BIOME_PREFIX, WORLD_OPTIONS_DOMAIN, WORLD_OPTIONS_META_KEY,
};

use std::ops::RangeInclusive;

/// `/speed` 接受的倍率。
pub const SPEED_RANGE: RangeInclusive<f32> = 0.1..=10.0;
/// `/tntspeed` 接受的每秒格数。
pub const TNT_SPEED_RANGE: RangeInclusive<u16> = 1..=200;

/// 游戏模式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    /// 生存。
    #[default]
    Survival,
    /// 创造。
    Creative,
    /// 冒险：默认禁止拆放方块，仅允许白名单标签工具/方块操作。
    Adventure,
    /// 旁观：穿墙飞行、隐身、免伤、不可改世界。
    Spectator,
}

impl GameMode {
    /// 全部游戏模式。
    pub const ALL: [Self; 4] = [
        Self::Survival,
        Self::Creative,
        Self::Adventure,
        Self::Spectator,
    ];

    /// 指令里的写法。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Survival => "survival",
            Self::Creative => "creative",
            Self::Adventure => "adventure",
            Self::Spectator => "spectator",
        }
    }

    /// 从规范名或缩写解析。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "survival" | "s" | "0" => Some(Self::Survival),
            "creative" | "c" | "1" => Some(Self::Creative),
            "adventure" | "a" | "2" => Some(Self::Adventure),
            "spectator" | "sp" | "3" => Some(Self::Spectator),
            _ => None,
        }
    }
}

/// `/ring` 改服务端的两件事；`/ring go` 是本地算落点后传送，不在这里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingCmd {
    /// 在北边放一座现成的大环。
    Build,
    /// 拆掉现成的大环。
    Clear,
}

/// 世界难度等级（`/difficulty`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    /// 和平。
    Peaceful,
    /// 简单。
    Easy,
    /// 普通（默认）。
    #[default]
    Normal,
    /// 困难。
    Hard,
}

impl Difficulty {
    /// 全部难度档位（顺序固定）。
    pub const ALL: [Self; 4] = [Self::Peaceful, Self::Easy, Self::Normal, Self::Hard];

    /// 指令里的规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Peaceful => "peaceful",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }

    /// 稳定的编码值。
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Peaceful => 0,
            Self::Easy => 1,
            Self::Normal => 2,
            Self::Hard => 3,
        }
    }

    /// [`Self::code`] 的逆。
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Peaceful),
            1 => Some(Self::Easy),
            2 => Some(Self::Normal),
            3 => Some(Self::Hard),
            _ => None,
        }
    }
}

/// `/locate` 支持的结构目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocateTarget {
    /// 地下终境圣所。
    Sanctum,
    /// 自然小村。
    Village,
}

impl LocateTarget {
    /// 指令里的规范名称。
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Sanctum => "sanctum",
            Self::Village => "village",
        }
    }
}

/// 一条创造、调试或回家指令。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cheat {
    /// 换游戏模式。
    Gamemode(GameMode),
    /// 开关飞行；`None` 为切换，只在本地有意义。
    Fly(Option<bool>),
    /// 移动速度倍率。
    Speed(f32),
    /// 重力手感，`Some(true)` 是旧的 32；`None` 为切换，只在本地有意义。
    Gravity(Option<bool>),
    /// 连锁爆炸每秒往外传多少格。
    TntSpeed(u16),
    /// 清空背包。
    Clear,
    /// 回血，不带数就回满。
    Heal(Option<u32>),
    /// 把当前位置设为重生点。
    Spawnpoint,
    /// 把当前位置记为家。
    SetHome,
    /// 回家。
    Home,
    /// 回世界出生点。
    Spawn,
    /// 开关世界的作弊，只有房主能用；`None` 为切换。
    Cheats(Option<bool>),
    /// 查看世界种子。
    Seed,
    /// 查看饮食状态。
    Diet,
    /// 死亡不掉落，整个世界生效并随存档保存；`None` 为查询。
    KeepInventory(Option<bool>),
    /// 先饿一截，带的饭菜马上能吃（试玩场景进场用）。
    Hunger,
    /// 在北边放一辆现成的载具，值是 `mw_vehicle_plan::PLANS` 里的编号。
    Vehicle(&'static str),
    /// 放或拆现成的大环。
    Ring(RingCmd),
}

impl Cheat {
    /// 指令名，不带斜杠。
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Gamemode(_) => "gamemode",
            Self::Fly(_) => "fly",
            Self::Speed(_) => "speed",
            Self::Gravity(_) => "gravity",
            Self::TntSpeed(_) => "tntspeed",
            Self::Clear => "clear",
            Self::Heal(_) => "heal",
            Self::Spawnpoint => "spawnpoint",
            Self::SetHome => "sethome",
            Self::Home => "home",
            Self::Spawn => "spawn",
            Self::Cheats(_) => "cheats",
            Self::Seed => "seed",
            Self::Diet => "diet",
            Self::KeepInventory(_) => "keepinventory",
            Self::Hunger => "hunger",
            Self::Vehicle(_) => "vehicle",
            Self::Ring(_) => "ring",
        }
    }

    /// 是否需要创造指令权限。其余的人人可用（`/cheats` 由宿主另判房主）。
    #[must_use]
    pub fn privileged(&self) -> bool {
        !matches!(
            self,
            Self::SetHome
                | Self::Home
                | Self::Spawn
                | Self::Cheats(_)
                | Self::Seed
                | Self::Diet
                | Self::KeepInventory(None)
        )
    }
}

/// 服务端记下的、移动核对要放宽的部分。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    /// `/fly` 开着。
    pub fly: bool,
    /// `/speed` 倍率。
    pub speed: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            fly: false,
            speed: 1.0,
        }
    }
}

impl Motion {
    /// 移动速度上限要乘的倍数；放慢时不收紧上限。
    #[must_use]
    pub fn limit_scale(&self) -> f32 {
        self.speed.max(1.0)
    }
}
