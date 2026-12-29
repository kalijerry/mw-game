//! 队伍颜色、碰撞规则、错误与单队配置类型。

use std::collections::BTreeSet;
use std::fmt;

/// 队伍名与成员标识的最大字节长度。
pub const MAX_TEAM_NAME_LEN: usize = 64;

/// 队伍颜色枚举。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TeamColor {
    /// 黑色。
    Black,
    /// 深蓝。
    DarkBlue,
    /// 深绿。
    DarkGreen,
    /// 深青。
    DarkCyan,
    /// 深红。
    DarkRed,
    /// 深紫。
    DarkPurple,
    /// 金色。
    Gold,
    /// 灰色。
    Gray,
    /// 深灰。
    DarkGray,
    /// 蓝色。
    Blue,
    /// 绿色。
    Green,
    /// 青色。
    Cyan,
    /// 红色。
    Red,
    /// 亮紫。
    LightPurple,
    /// 黄色。
    Yellow,
    /// 白色（默认）。
    #[default]
    White,
}

impl TeamColor {
    /// 指令里的规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::DarkBlue => "dark_blue",
            Self::DarkGreen => "dark_green",
            Self::DarkCyan => "dark_cyan",
            Self::DarkRed => "dark_red",
            Self::DarkPurple => "dark_purple",
            Self::Gold => "gold",
            Self::Gray => "gray",
            Self::DarkGray => "dark_gray",
            Self::Blue => "blue",
            Self::Green => "green",
            Self::Cyan => "cyan",
            Self::Red => "red",
            Self::LightPurple => "light_purple",
            Self::Yellow => "yellow",
            Self::White => "white",
        }
    }

    /// 从指令词解析颜色（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "black" => Some(Self::Black),
            "dark_blue" => Some(Self::DarkBlue),
            "dark_green" => Some(Self::DarkGreen),
            "dark_cyan" => Some(Self::DarkCyan),
            "dark_red" => Some(Self::DarkRed),
            "dark_purple" => Some(Self::DarkPurple),
            "gold" => Some(Self::Gold),
            "gray" => Some(Self::Gray),
            "dark_gray" => Some(Self::DarkGray),
            "blue" => Some(Self::Blue),
            "green" => Some(Self::Green),
            "cyan" => Some(Self::Cyan),
            "red" => Some(Self::Red),
            "light_purple" => Some(Self::LightPurple),
            "yellow" => Some(Self::Yellow),
            "white" => Some(Self::White),
            _ => None,
        }
    }
}

/// 同队/异队实体推挤碰撞规则。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollisionRule {
    /// 与所有实体正常碰撞（默认）。
    #[default]
    Always,
    /// 不与其他实体发生碰撞推挤。
    Never,
    /// 仅与非同队实体碰撞。
    PushOtherTeams,
    /// 仅与同队实体碰撞。
    PushOwnTeam,
}

impl CollisionRule {
    /// 全部碰撞规则（固定顺序）。
    pub const ALL: [Self; 4] = [
        Self::Always,
        Self::Never,
        Self::PushOtherTeams,
        Self::PushOwnTeam,
    ];

    /// 指令里的规范名称。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Never => "never",
            Self::PushOtherTeams => "push_other_teams",
            Self::PushOwnTeam => "push_own_team",
        }
    }

    /// 从指令词解析碰撞规则（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            "push_other_teams" | "pushotherteams" => Some(Self::PushOtherTeams),
            "push_own_team" | "pushownteam" => Some(Self::PushOwnTeam),
            _ => None,
        }
    }
}

/// 队伍操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamError(pub String);

impl fmt::Display for TeamError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TeamError {}

/// 单个队伍的配置与成员列表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TeamInfo {
    /// 队伍唯一标识。
    pub name: String,
    /// 显示名。
    pub display_name: String,
    /// 成员名前缀。
    pub prefix: String,
    /// 成员名后缀。
    pub suffix: String,
    /// 队伍颜色。
    pub color: TeamColor,
    /// 是否允许同队互相伤害（默认 `true`）。
    pub friendly_fire: bool,
    /// 是否允许看到同队隐身成员（默认 `true`）。
    pub see_friendly_invisibles: bool,
    /// 碰撞规则（默认 [`CollisionRule::Always`]）。
    pub collision_rule: CollisionRule,
    pub(super) members: BTreeSet<String>,
}

impl TeamInfo {
    pub(super) fn new(name: String) -> Self {
        Self {
            display_name: name.clone(),
            name,
            prefix: String::new(),
            suffix: String::new(),
            color: TeamColor::default(),
            friendly_fire: true,
            see_friendly_invisibles: true,
            collision_rule: CollisionRule::default(),
            members: BTreeSet::new(),
        }
    }

    /// 成员集合（有序）。
    #[must_use]
    pub fn members(&self) -> &BTreeSet<String> {
        &self.members
    }

    /// 是否包含指定成员。
    #[must_use]
    pub fn has_member(&self, member: &str) -> bool {
        self.members.contains(member)
    }

    /// 拼接前后缀后的展示名。
    #[must_use]
    pub fn format_name(&self, member: &str) -> String {
        format!("{}{member}{}", self.prefix, self.suffix)
    }
}

pub(super) fn validate_ident(raw: &str, kind: &str) -> Result<(), TeamError> {
    if raw.is_empty() {
        return Err(TeamError(format!("empty {kind} name")));
    }
    if raw.len() > MAX_TEAM_NAME_LEN {
        return Err(TeamError(format!(
            "{kind} name exceeds {MAX_TEAM_NAME_LEN} bytes"
        )));
    }
    if raw.chars().any(char::is_whitespace) {
        return Err(TeamError(format!(
            "{kind} name must not contain whitespace: {raw}"
        )));
    }
    Ok(())
}
