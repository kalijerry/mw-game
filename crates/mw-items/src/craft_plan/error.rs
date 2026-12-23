//! 连锁合成预检失败枚举与协议载荷上限校验。

use serde::{Deserialize, Serialize};

use super::{
    ChainCraftSpec, WorkstationTier, MAX_CHAIN_CONTAINERS, MAX_CHAIN_STEPS, MAX_RECIPE_ID_BYTES,
    MAX_TOTAL_RUNS,
};

/// 连锁合成规划与预检失败原因；任何失败均不得修改背包或容器状态。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PreflightError {
    /// 没有需要执行的合成步骤（目标已满足或链为空）。
    EmptyPlan,
    /// 配方标识不存在、为空或次数非法。
    UnknownRecipe {
        /// 非法或未知的配方标识。
        recipe_id: String,
    },
    /// 步骤数超过协议上限。
    TooManySteps {
        /// 请求步骤数。
        steps: usize,
        /// 允许上限。
        max: usize,
    },
    /// 累计合成次数超过协议上限。
    TooManyRuns {
        /// 请求累计次数。
        runs: u64,
        /// 允许上限。
        max: u32,
    },
    /// 候选容器数超过协议上限。
    TooManyContainers {
        /// 请求容器数。
        containers: usize,
        /// 允许上限。
        max: usize,
    },
    /// 随身 2×2 合成格无法执行需要 3×3 工作台的配方。
    NeedsWorkbench {
        /// 需要工作台的配方标识。
        recipe_id: String,
    },
    /// 配方不属于手工或工作台合成格工位。
    UnsupportedStation {
        /// 配方标识。
        recipe_id: String,
        /// 工位标识。
        station: String,
    },
    /// 原料数量不足。
    MissingMaterial {
        /// 缺失物品稳定键。
        item_key: String,
        /// 所需数量。
        need: u32,
        /// 当前可用数量。
        have: u32,
    },
    /// 缺少非消耗催化剂。
    MissingCatalyst {
        /// 催化剂稳定键。
        item_key: String,
    },
    /// 工具剩余耐久不足，预检提前拒绝以防中途损坏。
    InsufficientDurability {
        /// 工具稳定键。
        tool_key: String,
        /// 预计需消耗耐久。
        need: u32,
        /// 当前剩余耐久。
        have: u32,
    },
    /// 背包与行囊空槽不足，连最小单批都无法安全落地。
    InsufficientSpace {
        /// 至少需要的空位数。
        need_slots: usize,
        /// 当前可用空位数。
        have_slots: usize,
    },
}

impl ChainCraftSpec {
    /// 校验协议载荷的工位边长、步数、总次数、配方键与容器数量上限。
    pub fn validate_bounds(&self) -> Result<WorkstationTier, PreflightError> {
        let tier = WorkstationTier::from_dim(self.dim).ok_or_else(|| {
            PreflightError::UnsupportedStation {
                recipe_id: String::new(),
                station: format!("dim:{}", self.dim),
            }
        })?;
        if self.steps.is_empty() {
            return Err(PreflightError::EmptyPlan);
        }
        if self.steps.len() > MAX_CHAIN_STEPS {
            return Err(PreflightError::TooManySteps {
                steps: self.steps.len(),
                max: MAX_CHAIN_STEPS,
            });
        }
        if self.containers.len() > MAX_CHAIN_CONTAINERS {
            return Err(PreflightError::TooManyContainers {
                containers: self.containers.len(),
                max: MAX_CHAIN_CONTAINERS,
            });
        }
        let mut total_runs: u64 = 0;
        for step in &self.steps {
            let bytes = step.recipe_id.as_bytes();
            if bytes.is_empty()
                || bytes.len() > MAX_RECIPE_ID_BYTES
                || step.recipe_id.chars().any(char::is_whitespace)
                || step.runs == 0
            {
                return Err(PreflightError::UnknownRecipe {
                    recipe_id: step.recipe_id.clone(),
                });
            }
            total_runs = total_runs.saturating_add(u64::from(step.runs));
        }
        if total_runs > u64::from(MAX_TOTAL_RUNS) {
            return Err(PreflightError::TooManyRuns {
                runs: total_runs,
                max: MAX_TOTAL_RUNS,
            });
        }
        Ok(tier)
    }
}
