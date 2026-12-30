//! HUD 目标看板汇总与版本化 JSON 编解码。
//!
//! 本模块仅读取 [`PlanBookmarkStore`]、[`PlannerCatalog`] 与 [`IngredientPool`]，
//! 输出确定性的看板快照，不修改背包或容器状态。

use std::collections::BTreeMap;
use std::fmt;

use mw_items::bom::IngredientPool;
use serde::{Deserialize, Serialize};

use super::bookmark::PlanBookmarkStore;
use super::catalog::{PlannerCatalog, PlannerRes};
use super::ledger::{summarize_ledger, LedgerLine};
use super::tree::{build_plan_tree, PlanOptions, DEFAULT_MAX_DEPTH};

/// 目标看板快照格式版本。
pub const TARGET_BOARD_VERSION: u32 = 1;
/// 序列化目标看板 JSON 允许的最大字节数（64 KiB）。
pub const MAX_TARGET_BOARD_BYTES: usize = 64 * 1024;

/// 目标看板编解码错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BoardError {
    /// 文本长度超出上限。
    PayloadTooLarge {
        /// 实际字节数。
        len: usize,
        /// 允许上限。
        max: usize,
    },
    /// JSON 解析或编码失败。
    InvalidJson(String),
    /// 格式版本不受支持。
    UnsupportedVersion {
        /// 读到的版本。
        found: u32,
        /// 当前支持的版本。
        expected: u32,
    },
}

impl fmt::Display for BoardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PayloadTooLarge { len, max } => {
                write!(f, "target board payload too large: {len} > {max}")
            }
            Self::InvalidJson(msg) => write!(f, "invalid target board json: {msg}"),
            Self::UnsupportedVersion { found, expected } => {
                write!(
                    f,
                    "unsupported target board version {found} (expected {expected})"
                )
            }
        }
    }
}

impl std::error::Error for BoardError {}

/// 单条已钉住算料方案在 HUD 目标看板上的汇总条目。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardEntry {
    /// 书签方案名称。
    pub name: String,
    /// 目标资源。
    pub target: PlannerRes,
    /// 目标数量。
    pub target_count: u64,
    /// 配方树中的非叶子加工步骤总数。
    pub total_steps: usize,
    /// 已在书中勾选且仍存在于当前配方树内的加工步骤数。
    pub checked_steps: usize,
    /// 仅包含净缺口大于 0 的原料与流体行（按 `pool_key` 排序）。
    pub shortages: Vec<LedgerLine>,
    /// 该方案理论总机时（游戏毫秒）。
    pub total_time_ms: u64,
    /// 该方案累计能耗。
    pub total_energy: u64,
    /// 该方案活跃工位峰值功率之和。
    pub peak_power: u64,
    /// 是否存在环状配方阻断。
    pub has_cycle: bool,
}

impl BoardEntry {
    /// 返回步骤勾选进度百分比（0..=100）；无加工步骤时按 100 处理。
    pub fn progress_percent(&self) -> u8 {
        if self.total_steps == 0 {
            return 100;
        }
        let done = self.checked_steps.min(self.total_steps) as u64;
        let total = self.total_steps as u64;
        ((done.saturating_mul(100)) / total) as u8
    }

    /// 是否已齐料且无环路阻断。
    pub fn is_ready(&self) -> bool {
        self.shortages.is_empty() && !self.has_cycle
    }
}

/// 聚合全部已钉住书签方案的 HUD 目标看板快照。
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetBoard {
    /// 看板快照格式版本，固定为 [`TARGET_BOARD_VERSION`]。
    pub version: u32,
    /// 已钉住方案的汇总条目列表（保持书签顺序）。
    pub entries: Vec<BoardEntry>,
    /// 跨方案合并后的净缺口总账（对共享库存只扣减一次）。
    pub total_shortages: Vec<LedgerLine>,
    /// 全部已钉住方案的理论机时总和（游戏毫秒）。
    pub total_time_ms: u64,
    /// 全部已钉住方案的累计能耗总和。
    pub total_energy: u64,
    /// 全部已钉住方案的峰值功率之和。
    pub peak_power: u64,
    /// 任一已钉住方案存在环路阻断时为 `true`。
    pub has_cycle: bool,
}

impl Default for TargetBoard {
    fn default() -> Self {
        Self {
            version: TARGET_BOARD_VERSION,
            entries: Vec::new(),
            total_shortages: Vec::new(),
            total_time_ms: 0,
            total_energy: 0,
            peak_power: 0,
            has_cycle: false,
        }
    }
}

impl TargetBoard {
    /// 返回跨方案合并后的净缺口资源条数。
    pub fn shortage_count(&self) -> usize {
        self.total_shortages.len()
    }

    /// 若存在至少一条钉住条目且全部齐料无环路，返回 `true`。
    pub fn all_ready(&self) -> bool {
        !self.entries.is_empty() && self.entries.iter().all(BoardEntry::is_ready)
    }

    /// 编码为确定性 JSON 字符串，并校验体积上限。
    pub fn encode_json(&self) -> Result<String, BoardError> {
        let snapshot = Self {
            version: TARGET_BOARD_VERSION,
            ..self.clone()
        };
        let text = serde_json::to_string_pretty(&snapshot)
            .map_err(|e| BoardError::InvalidJson(e.to_string()))?;
        if text.len() > MAX_TARGET_BOARD_BYTES {
            return Err(BoardError::PayloadTooLarge {
                len: text.len(),
                max: MAX_TARGET_BOARD_BYTES,
            });
        }
        Ok(text)
    }

    /// 解码目标看板 JSON 并校验版本号与体积上限。
    pub fn decode_json(text: &str) -> Result<Self, BoardError> {
        if text.len() > MAX_TARGET_BOARD_BYTES {
            return Err(BoardError::PayloadTooLarge {
                len: text.len(),
                max: MAX_TARGET_BOARD_BYTES,
            });
        }
        let board: Self =
            serde_json::from_str(text).map_err(|e| BoardError::InvalidJson(e.to_string()))?;
        if board.version != TARGET_BOARD_VERSION {
            return Err(BoardError::UnsupportedVersion {
                found: board.version,
                expected: TARGET_BOARD_VERSION,
            });
        }
        Ok(board)
    }
}

/// 根据已钉住的书签构建 HUD 目标看板，共享库存只在总缺口计算时扣减一次。
pub fn build_target_board(
    store: &PlanBookmarkStore,
    catalog: &PlannerCatalog,
    pool: &IngredientPool,
) -> TargetBoard {
    let mut entries = Vec::new();
    let mut combined_gross: BTreeMap<String, (PlannerRes, u64, u64)> = BTreeMap::new();
    let mut total_time_ms: u64 = 0;
    let mut total_energy: u64 = 0;
    let mut peak_power: u64 = 0;
    let mut has_cycle = false;

    for bm in store.pinned() {
        let opts = PlanOptions {
            recipe_overrides: bm.recipe_overrides.clone(),
            reuse_held_stock: bm.reuse_held_stock,
            max_depth: DEFAULT_MAX_DEPTH,
        };
        let target_count = bm.count.max(1);
        let tree = build_plan_tree(catalog, bm.target.clone(), target_count, pool, &opts);
        let ledger = summarize_ledger(&tree, pool);

        let total_steps = tree.nodes.iter().filter(|n| !n.is_leaf).count();
        let checked_steps = tree
            .nodes
            .iter()
            .filter(|n| !n.is_leaf && bm.checked_steps.contains(&n.path))
            .count();

        let mut shortages = Vec::new();
        for line in ledger.raw_items.into_iter().chain(ledger.fluids) {
            let key = line.res.pool_key();
            combined_gross
                .entry(key)
                .and_modify(|(_, gross, bp)| {
                    *gross = gross.saturating_add(line.gross_need);
                    *bp = bp.saturating_add(line.byproduct_produced);
                })
                .or_insert_with(|| (line.res.clone(), line.gross_need, line.byproduct_produced));
            if line.net_shortage > 0 {
                shortages.push(line);
            }
        }
        shortages.sort_by_key(|l| l.res.pool_key());

        total_time_ms = total_time_ms.saturating_add(ledger.total_time_ms);
        total_energy = total_energy.saturating_add(ledger.total_energy);
        peak_power = peak_power.saturating_add(ledger.peak_power);
        has_cycle |= ledger.has_cycle;

        entries.push(BoardEntry {
            name: bm.name.clone(),
            target: bm.target.clone(),
            target_count,
            total_steps,
            checked_steps,
            shortages,
            total_time_ms: ledger.total_time_ms,
            total_energy: ledger.total_energy,
            peak_power: ledger.peak_power,
            has_cycle: ledger.has_cycle,
        });
    }

    let total_shortages = combined_gross
        .into_iter()
        .filter_map(|(key, (res, gross_need, byproduct_produced))| {
            let have = pool.total(&key);
            let net_shortage = gross_need.saturating_sub(have);
            (net_shortage > 0).then_some(LedgerLine {
                res,
                gross_need,
                have,
                net_shortage,
                byproduct_produced,
            })
        })
        .collect();

    TargetBoard {
        version: TARGET_BOARD_VERSION,
        entries,
        total_shortages,
        total_time_ms,
        total_energy,
        peak_power,
        has_cycle,
    }
}
