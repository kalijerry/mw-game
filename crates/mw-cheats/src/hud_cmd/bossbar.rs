//! Boss 血条（`/bossbar`）状态与注册表。

use super::HudCmdError;
use std::collections::{BTreeMap, BTreeSet};

/// Boss 血条标识最大字节长度。
pub const MAX_BOSSBAR_ID_LEN: usize = 64;

/// Boss 血条颜色。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BossBarColor {
    /// 粉色。
    Pink,
    /// 蓝色。
    Blue,
    /// 红色。
    Red,
    /// 绿色。
    Green,
    /// 黄色。
    Yellow,
    /// 紫色。
    Purple,
    /// 白色（默认）。
    #[default]
    White,
}

impl BossBarColor {
    /// 指令规范名。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Pink => "pink",
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Purple => "purple",
            Self::White => "white",
        }
    }

    /// 从指令词解析颜色（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "pink" => Some(Self::Pink),
            "blue" => Some(Self::Blue),
            "red" => Some(Self::Red),
            "green" => Some(Self::Green),
            "yellow" => Some(Self::Yellow),
            "purple" => Some(Self::Purple),
            "white" => Some(Self::White),
            _ => None,
        }
    }
}

/// Boss 血条分段样式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BossBarStyle {
    /// 连续进度条（默认）。
    #[default]
    Progress,
    /// 6 段刻度。
    Notched6,
    /// 10 段刻度。
    Notched10,
    /// 12 段刻度。
    Notched12,
    /// 20 段刻度。
    Notched20,
}

impl BossBarStyle {
    /// 对应的刻度段数；连续条返回 `0`。
    #[must_use]
    pub const fn segments(self) -> u8 {
        match self {
            Self::Progress => 0,
            Self::Notched6 => 6,
            Self::Notched10 => 10,
            Self::Notched12 => 12,
            Self::Notched20 => 20,
        }
    }

    /// 指令规范名。
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Progress => "progress",
            Self::Notched6 => "notched_6",
            Self::Notched10 => "notched_10",
            Self::Notched12 => "notched_12",
            Self::Notched20 => "notched_20",
        }
    }

    /// 从指令词解析分段样式（忽略大小写）。
    #[must_use]
    pub fn from_word(word: &str) -> Option<Self> {
        match word.to_ascii_lowercase().as_str() {
            "progress" => Some(Self::Progress),
            "notched_6" => Some(Self::Notched6),
            "notched_10" => Some(Self::Notched10),
            "notched_12" => Some(Self::Notched12),
            "notched_20" => Some(Self::Notched20),
            _ => None,
        }
    }
}

/// 单条 Boss 血条状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BossBar {
    /// 唯一标识。
    pub id: String,
    /// 显示标题。
    pub title: String,
    value: u64,
    max: u64,
    /// 颜色。
    pub color: BossBarColor,
    /// 分段样式。
    pub style: BossBarStyle,
    /// 总可见性开关。
    pub visible: bool,
    targets: BTreeSet<String>,
}

impl BossBar {
    /// 创建一条新 Boss 血条；`max` 必须 >= 1。
    pub fn new(id: &str, title: &str, max: u64) -> Result<Self, HudCmdError> {
        validate_id(id, "bossbar id")?;
        if max == 0 {
            return Err(HudCmdError("bossbar max must be >= 1".to_owned()));
        }
        Ok(Self {
            id: id.to_owned(),
            title: title.to_owned(),
            value: max,
            max,
            color: BossBarColor::default(),
            style: BossBarStyle::default(),
            visible: true,
            targets: BTreeSet::new(),
        })
    }

    /// 当前数值。
    #[must_use]
    pub const fn value(&self) -> u64 {
        self.value
    }

    /// 最大值（始终 >= 1）。
    #[must_use]
    pub const fn max(&self) -> u64 {
        self.max
    }

    /// 设置当前值并自动裁剪到 `0..=max`。
    pub fn set_value(&mut self, value: u64) {
        self.value = value.min(self.max);
    }

    /// 修改最大值（必须 >= 1）；若原 `value` 超出则同步下裁。
    pub fn set_max(&mut self, max: u64) -> Result<(), HudCmdError> {
        if max == 0 {
            return Err(HudCmdError("bossbar max must be >= 1".to_owned()));
        }
        self.max = max;
        self.value = self.value.min(self.max);
        Ok(())
    }

    /// 归一化进度（始终位于 `0.0..=1.0`）。
    #[must_use]
    pub fn progress(&self) -> f64 {
        (self.value as f64 / self.max as f64).clamp(0.0, 1.0)
    }

    /// 添加可见目标。
    pub fn add_target(&mut self, target: &str) -> Result<bool, HudCmdError> {
        validate_id(target, "target")?;
        Ok(self.targets.insert(target.to_owned()))
    }

    /// 移除可见目标。
    pub fn remove_target(&mut self, target: &str) -> bool {
        self.targets.remove(target)
    }

    /// 清空全部目标。
    pub fn clear_targets(&mut self) {
        self.targets.clear();
    }

    /// 当前目标集合（有序）。
    #[must_use]
    pub fn targets(&self) -> &BTreeSet<String> {
        &self.targets
    }

    /// 判断对指定目标是否可见。
    #[must_use]
    pub fn visible_to(&self, target: &str) -> bool {
        self.visible && self.targets.contains(target)
    }
}

/// Boss 血条注册表。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BossBarRegistry {
    bars: BTreeMap<String, BossBar>,
}

impl BossBarRegistry {
    /// 创建空注册表。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册新血条；重名或参数非法报错。
    pub fn create(&mut self, id: &str, title: &str, max: u64) -> Result<&mut BossBar, HudCmdError> {
        let bar = BossBar::new(id, title, max)?;
        if self.bars.contains_key(id) {
            return Err(HudCmdError(format!("bossbar already exists: {id}")));
        }
        self.bars.insert(id.to_owned(), bar);
        Ok(self.bars.get_mut(id).expect("just inserted"))
    }

    /// 删除指定血条。
    pub fn remove(&mut self, id: &str) -> Result<BossBar, HudCmdError> {
        self.bars
            .remove(id)
            .ok_or_else(|| HudCmdError(format!("unknown bossbar: {id}")))
    }

    /// 只读查询。
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&BossBar> {
        self.bars.get(id)
    }

    /// 可写查询。
    #[must_use]
    pub fn get_mut(&mut self, id: &str) -> Option<&mut BossBar> {
        self.bars.get_mut(id)
    }

    /// 返回对指定目标可见的全部血条（按 id 字典序）。
    #[must_use]
    pub fn visible_for(&self, target: &str) -> Vec<&BossBar> {
        self.bars
            .values()
            .filter(|bar| bar.visible_to(target))
            .collect()
    }

    pub(crate) fn bars(&self) -> &BTreeMap<String, BossBar> {
        &self.bars
    }
}

fn validate_id(raw: &str, kind: &str) -> Result<(), HudCmdError> {
    if raw.is_empty() {
        return Err(HudCmdError(format!("empty {kind}")));
    }
    if raw.len() > MAX_BOSSBAR_ID_LEN {
        return Err(HudCmdError(format!(
            "{kind} exceeds {MAX_BOSSBAR_ID_LEN} bytes"
        )));
    }
    if raw.chars().any(char::is_whitespace) {
        return Err(HudCmdError(format!(
            "{kind} must not contain whitespace: {raw}"
        )));
    }
    Ok(())
}
