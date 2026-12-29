//! 固定种子确定性词条重铸与锁定纯规则：展示词条池、概率区间、保底计数与费用校验。

use crate::catalog::find_enchant;
use crate::ops::validate_state;
use crate::reforge_pool::{build_weighted_pool, can_append, collect_locked, pick_weighted};
use crate::rng::SplitMix64;
use crate::types::{EnchantData, EnchantEntry, EnchantError, Lineage, TargetKind};
use std::fmt;

/// 重铸保底触发阈值：连续未出满级达到此次数后，下次重铸新词条必出上限等级。
pub const REFORGE_PITY_THRESHOLD: u8 = 4;
/// 偏好谱系的默认权重加成（未偏好谱系权重为 1）。
pub const PREFERRED_LINEAGE_WEIGHT: u32 = 3;
/// 普通谱系词条的基础权重。
pub const BASE_POOL_WEIGHT: u32 = 1;
/// 单次重铸可锁定的最大词条数（保留至少 1 个可变槽位）。
pub const MAX_LOCKED_ENTRIES: usize = 3;

/// 重铸预览或执行失败原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReforgeError {
    /// 指定的锁定词条不在当前装备上。
    LockedEntryMissing(String),
    /// 锁定词条数量超过上限 [`MAX_LOCKED_ENTRIES`]。
    TooManyLocks {
        /// 请求锁定数。
        locked: usize,
        /// 允许上限。
        max: usize,
    },
    /// 回收精华不足。
    InsufficientEssence {
        /// 需要精华。
        need: u64,
        /// 拥有精华。
        have: u64,
    },
    /// 历练经验不足。
    InsufficientXp {
        /// 需要历练。
        need: u64,
        /// 拥有历练。
        have: u64,
    },
    /// 没有可供重铸抽样的候选词条。
    EmptyCandidatePool,
    /// 当前或结果铭刻数据未通过规则校验。
    InvalidState(EnchantError),
}

impl fmt::Display for ReforgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LockedEntryMissing(id) => write!(f, "无法锁定不存在的词条：{id}"),
            Self::TooManyLocks { locked, max } => write!(f, "锁定词条超出上限（{locked}/{max}）"),
            Self::InsufficientEssence { need, have } => {
                write!(f, "回收精华不足（需要 {need}，当前 {have}）")
            }
            Self::InsufficientXp { need, have } => {
                write!(f, "历练经验不足（需要 {need}，当前 {have}）")
            }
            Self::EmptyCandidatePool => f.write_str("当前装备无可用重铸词条池"),
            Self::InvalidState(err) => write!(f, "重铸状态校验失败：{err}"),
        }
    }
}

impl std::error::Error for ReforgeError {}

/// 重铸候选池中的单条词条及其千分比概率区间 `[range_start_permille, range_end_permille)`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReforgePoolEntry {
    /// 词条稳定 ID。
    pub id: &'static str,
    /// 所属共鸣谱系。
    pub lineage: Lineage,
    /// 抽样权重。
    pub weight: u32,
    /// 归一化千分比概率（全部候选之和固定为 `1000`）。
    pub prob_permille: u16,
    /// 累计概率区间起点（含）。
    pub range_start_permille: u16,
    /// 累计概率区间终点（不含）。
    pub range_end_permille: u16,
}

/// 重铸前展示给玩家的预览信息。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReforgePreview {
    /// 目标装备部位。
    pub target: TargetKind,
    /// 将被原样保留的已锁定词条（按 `id` 升序）。
    pub locked_entries: Vec<EnchantEntry>,
    /// 本次重铸计划新抽样的槽位数量。
    pub roll_slots: usize,
    /// 候选词条池与概率区间。
    pub pool: Vec<ReforgePoolEntry>,
    /// 候选权重总和。
    pub total_weight: u64,
    /// 所需回收精华。
    pub essence_cost: u64,
    /// 所需历练经验。
    pub xp_cost: u64,
    /// 当前保底进度提供的满级概率加值（千分比；达到阈值时为 `1000`）。
    pub max_level_chance_permille: u16,
}

/// 重铸请求参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReforgeRequest<'a> {
    /// 基础随机种子（例如世界种子与玩家标识组合）。
    pub seed: u64,
    /// 重铸序号（每次重铸递增，保证可复现且不重复）。
    pub nonce: u64,
    /// 目标装备部位。
    pub target: TargetKind,
    /// 装备当前铭刻数据。
    pub current: &'a EnchantData,
    /// 需要锁定保留的词条 ID 列表。
    pub locked_ids: &'a [&'a str],
    /// 可选偏好谱系（命中词条权重提升为 [`PREFERRED_LINEAGE_WEIGHT`]）。
    pub preferred_lineage: Option<Lineage>,
    /// 当前共鸣阶位（`1..=3`）。
    pub tier: u8,
    /// 连续未出满级的保底计数。
    pub pity_count: u8,
    /// 期望最终常规词条总数（会被钳位到至少 `locked_ids.len() + 1` 且不超过容量上限）。
    pub desired_slots: usize,
}

/// 重铸执行结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReforgeResult {
    /// 重铸后的规范化铭刻数据（已通过 `validate_state`）。
    pub result: EnchantData,
    /// 原样保留的已锁定词条。
    pub kept_locked: Vec<EnchantEntry>,
    /// 本次新抽样生成的词条。
    pub rolled_entries: Vec<EnchantEntry>,
    /// 消耗的回收精华。
    pub essence_cost: u64,
    /// 消耗的历练经验。
    pub xp_cost: u64,
    /// 重铸后的新保底计数。
    pub next_pity_count: u8,
    /// 本次新词条中是否有任一条达到当前阶位/词条上限等级。
    pub hit_max_level: bool,
    /// 对应的重铸池与概率区间预览快照。
    pub preview: ReforgePreview,
}

/// 计算单次重铸费用：`(essence_cost, xp_cost)`。每锁定 1 条词条递增消耗。
pub const fn reforge_cost(locked_count: usize, tier: u8) -> (u64, u64) {
    let t = if tier == 0 { 1u64 } else { tier as u64 };
    let locks = locked_count as u64;
    let essence = 8 + t * 4 + locks * 10;
    let xp = 10 + t * 6 + locks * 8;
    (essence, xp)
}

/// 根据保底计数计算新词条命中上限等级的概率（千分比 `0..=1000`）。
pub const fn max_level_chance_permille(pity_count: u8) -> u16 {
    if pity_count >= REFORGE_PITY_THRESHOLD {
        1000
    } else {
        350 + (pity_count as u16) * 150
    }
}

/// 生成重铸预览：返回锁定项、候选词条池、归一化概率区间与费用。
pub fn preview_reforge_pool(req: &ReforgeRequest<'_>) -> Result<ReforgePreview, ReforgeError> {
    let locked_entries = collect_locked(req.current, req.locked_ids)?;
    let (pool, total_weight) =
        build_weighted_pool(req.target, &locked_entries, req.preferred_lineage);
    if pool.is_empty() {
        return Err(ReforgeError::EmptyCandidatePool);
    }
    let (essence_cost, xp_cost) = reforge_cost(locked_entries.len(), req.tier);
    let roll_slots = req
        .desired_slots
        .saturating_sub(locked_entries.len())
        .max(1);
    Ok(ReforgePreview {
        target: req.target,
        locked_entries,
        roll_slots,
        pool,
        total_weight,
        essence_cost,
        xp_cost,
        max_level_chance_permille: max_level_chance_permille(req.pity_count),
    })
}

/// 执行固定种子确定性重铸，校验锁定项、资源余额与最终状态合法性。
pub fn execute_reforge(
    req: &ReforgeRequest<'_>,
    available_essence: u64,
    available_xp: u64,
) -> Result<ReforgeResult, ReforgeError> {
    let preview = preview_reforge_pool(req)?;
    if available_essence < preview.essence_cost {
        return Err(ReforgeError::InsufficientEssence {
            need: preview.essence_cost,
            have: available_essence,
        });
    }
    if available_xp < preview.xp_cost {
        return Err(ReforgeError::InsufficientXp {
            need: preview.xp_cost,
            have: available_xp,
        });
    }

    let combined_seed = SplitMix64::new(req.seed ^ req.nonce.rotate_left(17)).next_u64();
    let mut rng = SplitMix64::new(combined_seed);
    let mut entries = preview.locked_entries.clone();
    let mut rolled_entries = Vec::new();
    let mut hit_max_level = false;
    let tier = req.tier.max(1);

    for _ in 0..preview.roll_slots {
        let remaining: Vec<ReforgePoolEntry> = preview
            .pool
            .iter()
            .filter(|p| can_append(req.target, &entries, p.id, 1))
            .cloned()
            .collect();
        let Some(picked_id) = pick_weighted(&mut rng, &remaining) else {
            break;
        };
        let max_lv = find_enchant(picked_id).map_or(1, |d| d.max_level);
        let cap = tier.min(max_lv).max(1);
        let roll = rng.next_bound(1000) as u16;
        let level = if roll < preview.max_level_chance_permille || cap == 1 {
            hit_max_level = true;
            cap
        } else {
            cap.saturating_sub(1).max(1)
        };
        let new_entry = EnchantEntry::new(picked_id, level);
        entries.push(new_entry.clone());
        rolled_entries.push(new_entry);
    }

    let mut result = EnchantData {
        imprints_used: req.current.imprints_used,
        entries,
        ..EnchantData::default()
    };
    result.sort_entries();
    validate_state(req.target, &result).map_err(ReforgeError::InvalidState)?;

    let next_pity_count = if hit_max_level {
        0
    } else {
        req.pity_count.saturating_add(1)
    };
    Ok(ReforgeResult {
        result,
        kept_locked: preview.locked_entries.clone(),
        rolled_entries,
        essence_cost: preview.essence_cost,
        xp_cost: preview.xp_cost,
        next_pity_count,
        hit_max_level,
        preview,
    })
}
