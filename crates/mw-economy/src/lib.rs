//! 观察式引导与奖励账本。调用方负责把账本变更与背包、仓库写入一起提交。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bag;
pub mod coin;
pub mod guide;
mod page;
pub mod quest;
pub mod rng;
mod save;
pub mod tools_coin_exchange_later;
pub mod tools_quest_guidance;
pub mod tools_quest_guidance_later;
pub mod tools_reward_bags_later;
pub mod trophy;

pub use bag::*;
pub use coin::*;
pub use guide::*;
pub use quest::*;
pub use rng::judge;
pub use trophy::*;

/// 内置兑换表定义（JSON 文本）。
pub const EXCHANGE_JSON: &str = include_str!("../data/exchange.json");
/// 内置奖励袋掉落表定义（JSON 文本）。
pub const BAGS_JSON: &str = include_str!("../data/bags.json");

/// 账本、数据表或指南页校验失败时返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataError(pub String);

impl std::fmt::Display for DataError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for DataError {}
impl From<serde_json::Error> for DataError {
    fn from(e: serde_json::Error) -> Self {
        Self(e.to_string())
    }
}
