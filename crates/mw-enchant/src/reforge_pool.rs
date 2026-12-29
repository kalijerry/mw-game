//! 重铸候选池构建、锁定校验与加权抽样辅助（配合 `reforge` 使用）。

use crate::catalog::CATALOG;
use crate::ops::validate_state;
use crate::reforge::{
    ReforgeError, ReforgePoolEntry, BASE_POOL_WEIGHT, MAX_LOCKED_ENTRIES, PREFERRED_LINEAGE_WEIGHT,
};
use crate::rng::SplitMix64;
use crate::types::{EnchantData, EnchantEntry, Lineage, TargetKind};

/// 收集并校验待锁定的词条列表，返回按 `id` 升序排列的副本。
pub(crate) fn collect_locked(
    current: &EnchantData,
    locked_ids: &[&str],
) -> Result<Vec<EnchantEntry>, ReforgeError> {
    if locked_ids.len() > MAX_LOCKED_ENTRIES {
        return Err(ReforgeError::TooManyLocks {
            locked: locked_ids.len(),
            max: MAX_LOCKED_ENTRIES,
        });
    }
    let mut locked = Vec::with_capacity(locked_ids.len());
    for &id in locked_ids {
        if locked.iter().any(|e: &EnchantEntry| e.id == id) {
            continue;
        }
        let Some(entry) = current.entries.iter().find(|e| e.id == id) else {
            return Err(ReforgeError::LockedEntryMissing(id.to_owned()));
        };
        locked.push(entry.clone());
    }
    locked.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(locked)
}

/// 判定给定词条能否在不违反互斥/容量/目标规则的前提下追加到当前列表。
pub(crate) fn can_append(
    target: TargetKind,
    entries: &[EnchantEntry],
    id: &str,
    level: u8,
) -> bool {
    let mut trial = EnchantData {
        entries: entries.to_vec(),
        ..EnchantData::default()
    };
    if trial.contains(id) {
        return false;
    }
    trial.entries.push(EnchantEntry::new(id, level));
    trial.sort_entries();
    validate_state(target, &trial).is_ok()
}

/// 构建重铸候选池并用最大余数法归一化为总和 `1000‰` 的连续概率区间。
pub(crate) fn build_weighted_pool(
    target: TargetKind,
    locked: &[EnchantEntry],
    preferred_lineage: Option<Lineage>,
) -> (Vec<ReforgePoolEntry>, u64) {
    let raw: Vec<(&'static str, Lineage, u32)> = CATALOG
        .iter()
        .filter(|d| !d.is_curse && d.targets.allows(target) && can_append(target, locked, d.id, 1))
        .map(|d| {
            let w = if preferred_lineage == Some(d.lineage) {
                PREFERRED_LINEAGE_WEIGHT
            } else {
                BASE_POOL_WEIGHT
            };
            (d.id, d.lineage, w)
        })
        .collect();
    if raw.is_empty() {
        return (Vec::new(), 0);
    }
    let total_weight: u64 = raw.iter().map(|(_, _, w)| *w as u64).sum();
    let mut probs: Vec<u16> = Vec::with_capacity(raw.len());
    let mut remainders: Vec<(u64, usize)> = Vec::with_capacity(raw.len());
    let mut assigned = 0u32;
    for (idx, (_, _, w)) in raw.iter().enumerate() {
        let scaled = (*w as u64) * 1000;
        let q = (scaled / total_weight) as u16;
        probs.push(q);
        remainders.push((scaled % total_weight, idx));
        assigned += q as u32;
    }
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let leftover = 1000u32.saturating_sub(assigned) as usize;
    for (_, idx) in remainders.into_iter().take(leftover) {
        probs[idx] += 1;
    }
    let mut cursor = 0u16;
    let pool = raw
        .into_iter()
        .zip(probs)
        .map(|((id, lineage, weight), prob_permille)| {
            let start = cursor;
            cursor = cursor.saturating_add(prob_permille);
            ReforgePoolEntry {
                id,
                lineage,
                weight,
                prob_permille,
                range_start_permille: start,
                range_end_permille: cursor,
            }
        })
        .collect();
    (pool, total_weight)
}

/// 按整数权重从候选池中确定性抽取一条词条 ID。
pub(crate) fn pick_weighted(
    rng: &mut SplitMix64,
    pool: &[ReforgePoolEntry],
) -> Option<&'static str> {
    let total: u64 = pool.iter().map(|p| p.weight as u64).sum();
    if total == 0 {
        return None;
    }
    let mut ticket = rng.next_u64() % total;
    for item in pool {
        let w = item.weight as u64;
        if ticket < w {
            return Some(item.id);
        }
        ticket -= w;
    }
    pool.last().map(|p| p.id)
}
