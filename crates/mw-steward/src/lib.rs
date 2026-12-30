//! 声明式基地自动化：只提出一批动作，由调用方核对后执行。
//!
//! Declarative base automation. A fire is a proposed action batch. The caller
//! must submit it as the current owner through normal authorization and command
//! validation. This crate never reads or mutates the world.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod engine;
mod observation;
mod validate;

use serde::{Deserialize, Serialize};

pub use engine::Engine;
pub use observation::Observation;
pub use validate::validate;

/// 单个基地允许注册的最大规则数量。
pub const MAX_RULES_PER_BASE: usize = 16;

/// 规则触发条件。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Cond {
    /// 物品库存严格低于阈值 `n` 时成立（未观测到的物品视为不成立）。
    StockBelow {
        /// 物品 ID。
        item: String,
        /// 库存下限阈值。
        n: u64,
    },
    /// 物品库存严格高于阈值 `n` 时成立（未观测到的物品视为不成立）。
    StockAbove {
        /// 物品 ID。
        item: String,
        /// 库存上限阈值。
        n: u64,
    },
    /// 基地处于断电状态时成立。
    PowerLost,
    /// 指定物品仓储已满时成立。
    StoreFull {
        /// 物品 ID。
        item: String,
    },
    /// 指定订单已逾期时成立。
    OrderLate {
        /// 订单 ID。
        order: u64,
    },
    /// 指定设备处于缺料状态时成立。
    Starved {
        /// 设备 ID。
        machine: u64,
    },
}

/// 规则触发后拟提交的动作。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Action {
    /// 按配方提交指定数量的生产订单。
    PlaceOrder {
        /// 配方 ID。
        recipe: String,
        /// 拟下单数量。
        qty: u32,
    },
    /// 启用或停用指定设备。
    SetMachineEnabled {
        /// 设备 ID。
        machine: u64,
        /// 目标启用状态。
        enabled: bool,
    },
    /// 发出通知提示。
    Notify,
}

/// 单条基地自动化规则定义。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    /// 全局唯一的规则 ID。
    pub id: u32,
    /// 规则所属的基地 ID。
    pub base: u32,
    /// 规则所属的拥有者 ID。
    pub owner: u64,
    /// 触发该规则所需的条件。
    pub when: Cond,
    /// 条件满足时拟执行的动作列表（1 至 3 项）。
    pub then: Vec<Action>,
    /// 每个游戏日内允许触发的最大次数（须大于 0）。
    pub daily_budget: u32,
    /// 两次触发之间的最小冷却时间，单位为毫秒（须不小于 60_000）。
    pub cooldown_ms: u64,
    /// 规则是否处于启用状态。
    pub enabled: bool,
}

/// 配方输入与输出物品查询接口，用于校验规则依赖关系。
pub trait Recipes {
    /// 返回指定配方消耗的输入物品列表；配方不存在时返回 `None`。
    fn inputs(&self, recipe: &str) -> Option<Vec<String>>;
    /// 返回指定配方产出的输出物品列表；配方不存在时返回 `None`。
    fn outputs(&self, recipe: &str) -> Option<Vec<String>>;
}

/// 规则校验或状态解码失败时返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RuleError {
    /// 同一基地的规则数量超过 [`MAX_RULES_PER_BASE`]。
    TooMany,
    /// 冷却时间低于最小允许值（60_000 毫秒）。
    BadCooldown,
    /// 每日触发配额为 0。
    BadBudget,
    /// 规则未包含任何动作。
    NoActions,
    /// 规则包含的动作数量超过上限（3 项）。
    TooManyActions,
    /// 动作引用了配方目录中不存在的配方 ID。
    UnknownRecipe(String),
    /// 同一基地内的规则依赖形成环，附带按最小 ID 旋转对齐的环上规则 ID 列表。
    Cycle(Vec<u32>),
    /// 存在重复的规则 ID。
    DuplicateId,
    /// 编码状态无法解码、结构非法或违反时钟与规范性约束。
    InvalidState,
}

/// 单次规则触发产生的待提交动作批次。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fire {
    /// 触发的规则 ID。
    pub rule: u32,
    /// 规则所属的基地 ID。
    pub base: u32,
    /// 规则拥有者 ID，调用方须以其身份提交动作。
    pub owner: u64,
    /// 本次触发提出的动作列表。
    pub actions: Vec<Action>,
}

/// 规则满足触发条件但本次步进未执行的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// 当日触发配额已耗尽（每个游戏日仅报告一次）。
    BudgetExhausted,
}

/// 单次 [`Engine::step`] 评估的输出结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepOut {
    /// 本次评估触发的动作批次列表。
    pub fires: Vec<Fire>,
    /// 本次被跳过的规则 ID 及原因列表。
    pub skipped: Vec<(u32, Skip)>,
}
