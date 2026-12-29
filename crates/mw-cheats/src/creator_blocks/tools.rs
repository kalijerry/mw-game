//! 拼图方块、屏障、可调光源与调试棒纯底座规则。
//!
//! 仅描述纯内存配置、可见性与状态轮换规则，无墙钟、线程或文件系统 I/O。

use crate::GameMode;
use std::collections::BTreeMap;
use std::fmt;

/// 可调光源最大亮度等级（`0..=15`）。
pub const MAX_LIGHT_LEVEL: u8 = 15;

/// 六向朝向枚举（用于拼图方块接口等）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BlockFacing {
    /// 北（`-Z`）。
    #[default]
    North,
    /// 南（`+Z`）。
    South,
    /// 东（`+X`）。
    East,
    /// 西（`-X`）。
    West,
    /// 上（`+Y`）。
    Up,
    /// 下（`-Y`）。
    Down,
}

impl BlockFacing {
    /// 返回相反朝向。
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::South => Self::North,
            Self::East => Self::West,
            Self::West => Self::East,
            Self::Up => Self::Down,
            Self::Down => Self::Up,
        }
    }

    /// 绕 Y 轴顺时针旋转 90°（上下保持不变）。
    #[must_use]
    pub const fn rotate_cw(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
            Self::Up => Self::Up,
            Self::Down => Self::Down,
        }
    }
}

/// 拼图方块接口配置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct JigsawConfig {
    /// 目标结构池标识。
    pub target_pool: String,
    /// 本端连接口名称。
    pub name: String,
    /// 对端目标连接口名称。
    pub target_name: String,
    /// 生成结束后替换为的最终方块状态标识。
    pub final_state: String,
    /// 接口朝向。
    pub facing: BlockFacing,
}

impl JigsawConfig {
    /// 校验拼图方块配置是否完整（目标池与自身接口名不可为空或含空白）。
    pub fn validate(&self) -> Result<(), CreatorBlockError> {
        if self.target_pool.trim().is_empty() || self.target_pool.chars().any(char::is_whitespace) {
            return Err(CreatorBlockError::InvalidJigsawField("target_pool"));
        }
        if self.name.trim().is_empty() || self.name.chars().any(char::is_whitespace) {
            return Err(CreatorBlockError::InvalidJigsawField("name"));
        }
        Ok(())
    }
}

/// 屏障方块规则：始终实心碰撞，仅创造模式手持屏障时显示标志。
#[must_use]
pub const fn barrier_is_visible(mode: GameMode, holding_barrier: bool) -> bool {
    matches!(mode, GameMode::Creative) && holding_barrier
}

/// 屏障方块是否参与实体碰撞（始终为 `true`）。
#[must_use]
pub const fn barrier_is_solid() -> bool {
    true
}

/// 可调光源方块状态（隐形无碰撞，`0..=15` 亮度）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LightBlockState {
    level: u8,
}

impl LightBlockState {
    /// 构造光源状态，亮度自动钳制到 `0..=15`。
    #[must_use]
    pub const fn new(level: u8) -> Self {
        Self {
            level: if level > MAX_LIGHT_LEVEL {
                MAX_LIGHT_LEVEL
            } else {
                level
            },
        }
    }

    /// 当前亮度等级（`0..=15`）。
    #[must_use]
    pub const fn level(self) -> u8 {
        self.level
    }

    /// 右键交互：亮度逐级循环递增（`15 -> 0`）。
    pub fn cycle_right_click(&mut self) -> u8 {
        self.level = (self.level + 1) % (MAX_LIGHT_LEVEL + 1);
        self.level
    }

    /// 是否显示光源标志（仅创造模式手持光源时可见）。
    #[must_use]
    pub const fn is_visible(self, mode: GameMode, holding_light: bool) -> bool {
        matches!(mode, GameMode::Creative) && holding_light
    }

    /// 是否参与实体碰撞（隐形光源始终为 `false`）。
    #[must_use]
    pub const fn is_solid(self) -> bool {
        false
    }
}

/// 创作方块或调试棒操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CreatorBlockError {
    /// 拼图方块字段非法。
    InvalidJigsawField(&'static str),
    /// 非创造模式禁止使用调试棒。
    DebugStickForbidden(GameMode),
    /// 方块无任何可轮换属性。
    NoProperties,
    /// 属性候选值为空。
    EmptyPropertyValues(String),
}

impl fmt::Display for CreatorBlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidJigsawField(field) => write!(f, "invalid jigsaw field: {field}"),
            Self::DebugStickForbidden(mode) => {
                write!(f, "debug stick forbidden in mode: {}", mode.word())
            }
            Self::NoProperties => write!(f, "block has no cycleable properties"),
            Self::EmptyPropertyValues(prop) => {
                write!(f, "property has no candidate values: {prop}")
            }
        }
    }
}

impl std::error::Error for CreatorBlockError {}

/// 调试棒的确定性属性轮换状态（按方块类型记录当前选中属性）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DebugStickState {
    selected: BTreeMap<String, String>,
}

impl DebugStickState {
    /// 查询某方块类型当前选中的属性名。
    #[must_use]
    pub fn selected_property(&self, block_id: &str) -> Option<&str> {
        self.selected.get(block_id).map(String::as_str)
    }

    /// 左键：切换到下一（或反向）可选属性名。
    pub fn select_next_property<'a>(
        &mut self,
        mode: GameMode,
        block_id: &str,
        properties: &'a [&str],
        reverse: bool,
    ) -> Result<&'a str, CreatorBlockError> {
        if !matches!(mode, GameMode::Creative) {
            return Err(CreatorBlockError::DebugStickForbidden(mode));
        }
        if properties.is_empty() {
            return Err(CreatorBlockError::NoProperties);
        }
        let next = match self.selected.get(block_id) {
            Some(cur) => {
                let idx = properties
                    .iter()
                    .position(|p| *p == cur.as_str())
                    .unwrap_or(0);
                let step = if reverse { properties.len() - 1 } else { 1 };
                properties[(idx + step) % properties.len()]
            }
            None => properties[0],
        };
        self.selected.insert(block_id.to_owned(), next.to_owned());
        Ok(next)
    }

    /// 右键：轮换指定属性的值并返回新值（可反向）。
    pub fn cycle_value<'a>(
        &self,
        mode: GameMode,
        property_name: &str,
        current_value: &str,
        candidates: &'a [&str],
        reverse: bool,
    ) -> Result<&'a str, CreatorBlockError> {
        if !matches!(mode, GameMode::Creative) {
            return Err(CreatorBlockError::DebugStickForbidden(mode));
        }
        if candidates.is_empty() {
            return Err(CreatorBlockError::EmptyPropertyValues(
                property_name.to_owned(),
            ));
        }
        let idx = candidates
            .iter()
            .position(|v| *v == current_value)
            .unwrap_or(0);
        let step = if reverse { candidates.len() - 1 } else { 1 };
        Ok(candidates[(idx + step) % candidates.len()])
    }
}
