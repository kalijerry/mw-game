//! 敌对生物配置表解析、校验与生成光照阈值。

use crate::{check_drops, DropRule, GuardLink};
use serde::Deserialize;
use std::collections::BTreeSet;

/// 内置敌对生物配置表原始 JSON 文本。
pub const MOBS_JSON: &str = include_str!("../data/mobs.json");
/// 允许敌对生物生成的最高光照等级。
pub const HOSTILE_SPAWN_MAX_LIGHT: u8 = 3;
/// 判断给定光照等级是否允许生成敌对生物。
pub fn can_spawn_hostile(light: u8) -> bool {
    light <= HOSTILE_SPAWN_MAX_LIGHT
}
/// 敌对生物变种能力类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ability {
    /// 扑跃接近目标。
    Leap,
    /// 远程攻击。
    Ranged,
    /// 冲刺突进。
    Dash,
    /// 结群协同。
    Pack,
}
/// 基础敌对生物种类定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MobKind {
    /// 生物标识。
    pub id: String,
    /// 基础档位。
    pub tier: u8,
    /// 击退抗性（千分比 `0..=1000`），缺省为 `0`。
    #[serde(default)]
    pub knockback_resistance_permille: u16,
    /// 三种能力变种列表。
    pub variants: Vec<Variant>,
}
/// 敌对生物能力变种定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Variant {
    /// 变种标识。
    pub id: String,
    /// 变种能力类别。
    pub ability: Ability,
}
/// 生物表、守护关系与掉落规则的汇总配置。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MobTable {
    /// 基础敌对生物列表。
    pub kinds: Vec<MobKind>,
    /// 方块与守护生物绑定表。
    #[serde(default)]
    pub guard_links: Vec<GuardLink>,
    /// 掉落及非战斗替代来源规则。
    #[serde(default)]
    pub drops: Vec<DropRule>,
}

/// 生物或掉落数据校验错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DataError {
    /// 配置格式或字段约束非法。
    Invalid(String),
    /// 掉落物缺少非战斗获取来源。
    MissingAlternative(String),
    /// 主线必需物品仅能通过战斗获取。
    MainlineOnly(String),
}
impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(msg) => f.write_str(msg),
            Self::MissingAlternative(id) => write!(f, "no noncombat source for {id}"),
            Self::MainlineOnly(id) => write!(f, "progression requires combat for {id}"),
        }
    }
}
impl std::error::Error for DataError {}
impl MobTable {
    /// 解析并校验生物配置表 JSON，拒绝重复标识、非法变种与缺少非战斗来源的掉落。
    pub fn from_json(text: &str) -> Result<Self, DataError> {
        let table: Self =
            serde_json::from_str(text).map_err(|e| DataError::Invalid(e.to_string()))?;
        let mut ids = BTreeSet::new();
        for kind in &table.kinds {
            if kind.id.is_empty()
                || !ids.insert(&kind.id)
                || kind.variants.len() != 3
                || kind.knockback_resistance_permille > 1_000
            {
                return Err(DataError::Invalid(format!("invalid mob {}", kind.id)));
            }
            let mut abilities = BTreeSet::new();
            for v in &kind.variants {
                if v.id.is_empty() || !ids.insert(&v.id) || !abilities.insert(v.ability) {
                    return Err(DataError::Invalid(format!("invalid variant {}", v.id)));
                }
            }
        }
        let mut blocks = BTreeSet::new();
        for link in &table.guard_links {
            if link.block.is_empty() || link.creature.is_empty() || !blocks.insert(&link.block) {
                return Err(DataError::Invalid(format!(
                    "invalid guard link {}",
                    link.block
                )));
            }
        }
        if let Some(err) = check_drops(&table.drops).into_iter().next() {
            return Err(err);
        }
        Ok(table)
    }
    /// 按生物标识查找基础种类定义。
    pub fn kind(&self, id: &str) -> Option<&MobKind> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// 按生物或其变体标识查询击退抗性（千分比 `0..=1000`），未知标识返回 `0`。
    pub fn knockback_resistance(&self, id: &str) -> u16 {
        self.kinds
            .iter()
            .find(|k| k.id == id || k.variants.iter().any(|v| v.id == id))
            .map_or(0, |k| k.knockback_resistance_permille)
    }
}
