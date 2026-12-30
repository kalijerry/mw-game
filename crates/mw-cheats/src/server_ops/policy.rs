//! 独立服务端自动备份轮转与单人运维配额治理规则。
//!
//! 本模块保持纯内存与确定性：只接受逻辑游戏刻 `u64` 与快照元数据，
//! 不读取墙钟、不触发真实文件系统 I/O。

use std::cmp::Reverse;

/// 单份存档备份快照元数据（不含真实磁盘路径）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupRecord {
    /// 备份唯一标识（用于稳定排序与输出删除清单）。
    pub id: String,
    /// 创建时的逻辑游戏刻。
    pub created_tick: u64,
    /// 备份归档字节大小。
    pub size_bytes: u64,
    /// 是否钉选保护；钉选快照不会被自动轮转淘汰。
    pub pinned: bool,
}

impl BackupRecord {
    /// 构造一条未钉选的备份记录。
    #[must_use]
    pub fn new(id: impl Into<String>, created_tick: u64, size_bytes: u64) -> Self {
        Self {
            id: id.into(),
            created_tick,
            size_bytes,
            pinned: false,
        }
    }

    /// 构造一条钉选保护的备份记录。
    #[must_use]
    pub fn pinned(id: impl Into<String>, created_tick: u64, size_bytes: u64) -> Self {
        Self {
            id: id.into(),
            created_tick,
            size_bytes,
            pinned: true,
        }
    }
}

/// 自动备份轮转淘汰策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupRotationPolicy {
    /// 最多保留的备份份数（含钉选快照）。
    pub max_count: usize,
    /// 备份总容量预算（字节，含钉选快照）。
    pub max_total_bytes: u64,
}

impl Default for BackupRotationPolicy {
    fn default() -> Self {
        Self {
            max_count: 10,
            max_total_bytes: 512 * 1024 * 1024,
        }
    }
}

/// 备份轮转淘汰原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvictionReason {
    /// 超出最大保留份数上限。
    OverMaxCount,
    /// 超出总容量字节预算。
    OverTotalBytes,
}

/// 备份轮转计划中的单条删除项。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvictionEntry {
    /// 待删除的备份标识。
    pub id: String,
    /// 淘汰原因。
    pub reason: EvictionReason,
}

/// 备份轮转计算结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RotationPlan {
    /// 保留的备份标识列表（按最新优先确定性排序）。
    pub keep_ids: Vec<String>,
    /// 待删除的备份条目列表（按最旧优先确定性排序）。
    pub delete: Vec<EvictionEntry>,
    /// 保留快照合计占用字节数。
    pub retained_bytes: u64,
}

impl RotationPlan {
    /// 仅返回待删除的备份标识列表。
    #[must_use]
    pub fn delete_ids(&self) -> Vec<&str> {
        self.delete.iter().map(|e| e.id.as_str()).collect()
    }
}

/// 根据保留份数与总容量预算，确定性计算需要保留与删除的备份清单。
///
/// 规则：
/// - 钉选快照一律保留，但其份数与字节大小仍计入配额；
/// - 未钉选快照按 `(created_tick DESC, id DESC)` 最新优先评估；
/// - 删除清单按 `(created_tick ASC, id ASC)` 最旧优先输出。
#[must_use]
pub fn plan_backup_rotation(
    records: &[BackupRecord],
    policy: BackupRotationPolicy,
) -> RotationPlan {
    let mut kept_entries: Vec<&BackupRecord> = Vec::new();
    let mut unpinned: Vec<&BackupRecord> = Vec::new();
    let mut total_bytes: u64 = 0;

    for rec in records {
        if rec.pinned {
            kept_entries.push(rec);
            total_bytes = total_bytes.saturating_add(rec.size_bytes);
        } else {
            unpinned.push(rec);
        }
    }

    unpinned.sort_by_key(|r| (Reverse(r.created_tick), Reverse(r.id.as_str())));

    let mut delete_records: Vec<(&BackupRecord, EvictionReason)> = Vec::new();
    for rec in unpinned {
        if kept_entries.len() >= policy.max_count {
            delete_records.push((rec, EvictionReason::OverMaxCount));
            continue;
        }
        let next_bytes = total_bytes.saturating_add(rec.size_bytes);
        if next_bytes > policy.max_total_bytes {
            delete_records.push((rec, EvictionReason::OverTotalBytes));
            continue;
        }
        kept_entries.push(rec);
        total_bytes = next_bytes;
    }

    kept_entries.sort_by_key(|r| (Reverse(r.created_tick), Reverse(r.id.as_str())));
    delete_records.sort_by_key(|(r, _)| (r.created_tick, r.id.as_str()));

    RotationPlan {
        keep_ids: kept_entries.into_iter().map(|r| r.id.clone()).collect(),
        delete: delete_records
            .into_iter()
            .map(|(r, reason)| EvictionEntry {
                id: r.id.clone(),
                reason,
            })
            .collect(),
        retained_bytes: total_bytes,
    }
}

/// 单人区块加载、实体堆叠与爆炸防护配额策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuotaPolicy {
    /// 单名玩家允许同时加载的最大区块数。
    pub max_loaded_chunks_per_player: u32,
    /// 单个逻辑格子/区块堆叠桶允许的最大实体数量。
    pub max_entities_per_cell: u32,
    /// 单次爆炸允许的最大半径（格）。
    pub max_explosion_radius: u32,
    /// 单刻允许爆炸破坏的最大方块数量。
    pub max_explosion_blocks_per_tick: u32,
    /// 是否允许爆炸破坏地形方块。
    pub allow_explosion_block_damage: bool,
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            max_loaded_chunks_per_player: 169,
            max_entities_per_cell: 24,
            max_explosion_radius: 8,
            max_explosion_blocks_per_tick: 128,
            allow_explosion_block_damage: true,
        }
    }
}

/// 通用配额治理判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuotaVerdict {
    /// 允许执行。
    Allow,
    /// 拒绝执行，并给出超限后的总量与配置上限。
    Deny {
        /// 若执行将达到的总量。
        attempted: u32,
        /// 策略上限。
        limit: u32,
    },
}

/// 爆炸防护判定结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionVerdict {
    /// 允许按请求破坏方块。
    Allow,
    /// 方块破坏已被策略禁用（仅保留伤害/击退，不改地形）。
    SuppressBlockDamage,
    /// 爆炸半径超出上限。
    DenyRadius {
        /// 请求半径。
        radius: u32,
        /// 允许最大半径。
        limit: u32,
    },
    /// 本刻爆炸破坏方块数超出预算。
    DenyBlockBudget {
        /// 本刻累计拟破坏方块数。
        attempted: u32,
        /// 本刻预算上限。
        limit: u32,
    },
}

impl QuotaPolicy {
    /// 判定单名玩家是否可以继续加载指定数量的区块。
    #[must_use]
    pub fn check_chunk_load(&self, loaded_chunks: u32, additional: u32) -> QuotaVerdict {
        check_cap(loaded_chunks, additional, self.max_loaded_chunks_per_player)
    }

    /// 判定指定堆叠桶内是否允许继续生成或并入实体。
    #[must_use]
    pub fn check_entity_stack(&self, current_in_cell: u32, spawning: u32) -> QuotaVerdict {
        check_cap(current_in_cell, spawning, self.max_entities_per_cell)
    }

    /// 判定一次爆炸是否符合防破坏、半径与单刻方块预算。
    #[must_use]
    pub fn check_explosion(
        &self,
        radius: u32,
        estimated_blocks: u32,
        blocks_used_this_tick: u32,
    ) -> ExplosionVerdict {
        if !self.allow_explosion_block_damage {
            return ExplosionVerdict::SuppressBlockDamage;
        }
        if radius > self.max_explosion_radius {
            return ExplosionVerdict::DenyRadius {
                radius,
                limit: self.max_explosion_radius,
            };
        }
        let attempted = blocks_used_this_tick.saturating_add(estimated_blocks);
        if attempted > self.max_explosion_blocks_per_tick {
            return ExplosionVerdict::DenyBlockBudget {
                attempted,
                limit: self.max_explosion_blocks_per_tick,
            };
        }
        ExplosionVerdict::Allow
    }
}

fn check_cap(current: u32, delta: u32, limit: u32) -> QuotaVerdict {
    let attempted = current.saturating_add(delta);
    if attempted <= limit {
        QuotaVerdict::Allow
    } else {
        QuotaVerdict::Deny { attempted, limit }
    }
}
