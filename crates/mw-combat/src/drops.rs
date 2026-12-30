//! 战斗掉落规则校验：确保掉落物均具备非战斗获取途径。

use crate::DataError;
use serde::Deserialize;
use std::collections::BTreeSet;

/// 物品的战斗掉落来源与非战斗替代来源声明。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DropRule {
    /// 物品标识。
    pub item: String,
    /// 可掉落该物品的生物标识列表。
    pub from: Vec<String>,
    /// 非战斗获取途径列表。
    pub noncombat: Vec<String>,
}
impl DropRule {
    fn has_alternative(&self) -> bool {
        self.noncombat.iter().any(|name| !name.trim().is_empty())
    }
}
/// 检查每条掉落规则是否至少声明了一个非空非战斗替代来源。
pub fn check_drops(rules: &[DropRule]) -> Vec<DataError> {
    rules
        .iter()
        .filter(|r| !r.has_alternative())
        .map(|r| DataError::MissingAlternative(r.item.clone()))
        .collect()
}
/// 检查主线必需物品是否被限制为仅能通过战斗掉落获取。
pub fn check_mainline(required: &[&str], rules: &[DropRule]) -> Vec<DataError> {
    let mut blocked = BTreeSet::new();
    for &id in required {
        let matches = rules.iter().filter(|r| r.item == id);
        if matches.clone().any(|r| !r.from.is_empty())
            && !matches.clone().any(DropRule::has_alternative)
        {
            blocked.insert(id);
        }
    }
    blocked
        .into_iter()
        .map(|id| DataError::MainlineOnly(id.to_owned()))
        .collect()
}
