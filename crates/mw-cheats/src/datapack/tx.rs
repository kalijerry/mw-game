//! `/reload` 热重载原子事务规划器。
//!
//! 对比新旧数据包摘要、生成确定性加载计划与冲突报告，并在事务开始前捕获回滚快照；
//! 任一步校验或提交失败时保持现有快照与 `generation` 不变。

mod digest;

use digest::{compute_diffs, detect_conflicts};
pub use digest::{EntryConflict, PackChangeKind, PackDiff, PackDigest, PackSummary, ReloadAction};

use std::collections::BTreeMap;
use std::fmt;

use super::{
    DataPack, DataPackError, PackOrder, PackSnapshot, ReloadReport, ReloadableRegistry,
    ResourceCategory,
};

/// 冲突处理策略。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConflictPolicy {
    /// 允许高优先级包覆盖低优先级包同名条目，仅在计划中记录冲突详情。
    #[default]
    AllowOverride,
    /// 一旦检测到跨包同名条目覆盖，立即拒绝生成重载事务。
    RejectConflicts,
}

/// 一次重载事务的完整执行计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReloadPlan {
    /// 规划时的当前快照代次。
    pub from_generation: u64,
    /// 提交成功后预期到达的快照代次。
    pub to_generation: u64,
    /// 新加载顺序下的启用包 ID 列表（低 -> 高优先级）。
    pub ordered_packs: Vec<String>,
    /// 全部数据包的新旧差量记录（按 `pack_id` 字典序）。
    pub diffs: Vec<PackDiff>,
    /// 执行动作序列（先卸载，再按加载顺序执行加载/重载/保留）。
    pub actions: Vec<ReloadAction>,
    /// 启用包之间的同名条目冲突列表（按 `(分类, 条目 ID)` 字典序）。
    pub conflicts: Vec<EntryConflict>,
    /// 计划中全部启用包摘要的聚合指纹。
    pub summary_digest: PackDigest,
}

impl ReloadPlan {
    /// 是否存在任意包的新增、移除、内容变更或启停切换。
    #[must_use]
    pub fn has_changes(&self) -> bool {
        self.diffs
            .iter()
            .any(|d| d.kind != PackChangeKind::Unchanged)
    }

    /// 是否存在跨包同名条目覆盖冲突。
    #[must_use]
    pub fn has_conflicts(&self) -> bool {
        !self.conflicts.is_empty()
    }
}

/// 事务启动前捕获的回滚快照。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RollbackSnapshot<T> {
    /// 保存快照时的注册表代次。
    pub saved_at_generation: u64,
    /// 旧的已解析条目快照。
    pub snapshot: PackSnapshot<T>,
    /// 旧的数据包摘要映射。
    pub summaries: BTreeMap<String, PackSummary>,
}

/// 重载事务生命周期状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReloadTxState {
    /// 已完成规划与快照捕获，等待提交或回滚。
    Planned,
    /// 已成功提交到注册表。
    Committed,
    /// 已回滚（显式回滚或提交失败触发）。
    RolledBack,
}

/// 重载事务规划与执行错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReloadTxError {
    /// 底层数据包清单、顺序或条目解析错误。
    DataPack(DataPackError),
    /// 在 `ConflictPolicy::RejectConflicts` 策略下检测到同名条目冲突。
    ConflictsDetected(Vec<EntryConflict>),
    /// 事务已处于终态（已提交或已回滚），禁止重复操作。
    AlreadyFinalized(ReloadTxState),
    /// 提交时注册表代次已变化，当前计划过期。
    StaleGeneration {
        /// 规划时期望的代次。
        expected: u64,
        /// 注册表当前实际代次。
        found: u64,
    },
}

impl From<DataPackError> for ReloadTxError {
    fn from(err: DataPackError) -> Self {
        Self::DataPack(err)
    }
}

impl fmt::Display for ReloadTxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DataPack(err) => write!(f, "{err}"),
            Self::ConflictsDetected(conflicts) => {
                write!(f, "detected {} entry conflict(s)", conflicts.len())
            }
            Self::AlreadyFinalized(state) => write!(f, "transaction already finalized: {state:?}"),
            Self::StaleGeneration { expected, found } => {
                write!(
                    f,
                    "stale plan generation: expected {expected}, found {found}"
                )
            }
        }
    }
}

impl std::error::Error for ReloadTxError {}

/// `/reload` 原子重载事务，封装执行计划、新摘要与失败回滚快照。
#[derive(Clone, Debug)]
pub struct ReloadTransaction<T> {
    plan: ReloadPlan,
    new_summaries: BTreeMap<String, PackSummary>,
    rollback: RollbackSnapshot<T>,
    state: ReloadTxState,
}

impl<T: Clone> ReloadTransaction<T> {
    /// 对比新旧数据包摘要、检测跨包冲突并生成待提交的原子重载事务。
    pub fn plan(
        registry: &ReloadableRegistry<T>,
        old_summaries: &BTreeMap<String, PackSummary>,
        order: &PackOrder,
        packs: &[DataPack],
        policy: ConflictPolicy,
    ) -> Result<Self, ReloadTxError> {
        let expected_format = registry.expected_format();
        let ordered = order.resolve(packs, expected_format)?;
        for pack in packs {
            pack.validate(expected_format)?;
        }

        let new_summaries: BTreeMap<String, PackSummary> = packs
            .iter()
            .map(|p| (p.manifest.id.clone(), PackSummary::from_pack(p)))
            .collect();
        let diffs = compute_diffs(old_summaries, &new_summaries);
        let diff_by_id: BTreeMap<&str, PackChangeKind> =
            diffs.iter().map(|d| (d.pack_id.as_str(), d.kind)).collect();
        let conflicts = detect_conflicts(&ordered);
        if policy == ConflictPolicy::RejectConflicts && !conflicts.is_empty() {
            return Err(ReloadTxError::ConflictsDetected(conflicts));
        }

        let mut actions = Vec::new();
        for diff in &diffs {
            if matches!(
                diff.kind,
                PackChangeKind::Removed | PackChangeKind::Disabled
            ) {
                actions.push(ReloadAction::Unload {
                    pack_id: diff.pack_id.clone(),
                });
            }
        }
        let ordered_packs: Vec<String> = ordered.iter().map(|p| p.manifest.id.clone()).collect();
        for pack_id in &ordered_packs {
            let kind = diff_by_id.get(pack_id.as_str()).copied();
            let action = match kind {
                Some(PackChangeKind::Added | PackChangeKind::Enabled) => ReloadAction::Load {
                    pack_id: pack_id.clone(),
                },
                Some(PackChangeKind::Modified) => ReloadAction::Reload {
                    pack_id: pack_id.clone(),
                },
                _ => ReloadAction::Keep {
                    pack_id: pack_id.clone(),
                },
            };
            actions.push(action);
        }

        let summary_digest = PackDigest::combine_summaries(
            ordered_packs.iter().filter_map(|id| new_summaries.get(id)),
        );
        let from_generation = registry.generation();
        let rollback = RollbackSnapshot {
            saved_at_generation: from_generation,
            snapshot: registry.snapshot().clone(),
            summaries: old_summaries.clone(),
        };

        Ok(Self {
            plan: ReloadPlan {
                from_generation,
                to_generation: from_generation + 1,
                ordered_packs,
                diffs,
                actions,
                conflicts,
                summary_digest,
            },
            new_summaries,
            rollback,
            state: ReloadTxState::Planned,
        })
    }

    /// 返回本次事务的只读执行计划。
    #[must_use]
    pub fn plan_info(&self) -> &ReloadPlan {
        &self.plan
    }

    /// 返回当前事务状态。
    #[must_use]
    pub fn state(&self) -> ReloadTxState {
        self.state
    }

    /// 返回规划时捕获的回滚快照。
    #[must_use]
    pub fn rollback_snapshot(&self) -> &RollbackSnapshot<T> {
        &self.rollback
    }

    /// 返回新一批数据包对应的摘要映射。
    #[must_use]
    pub fn new_summaries(&self) -> &BTreeMap<String, PackSummary> {
        &self.new_summaries
    }

    /// 原子提交事务到注册表；校验或解析失败时自动标记回滚并保留旧快照。
    pub fn commit<F>(
        &mut self,
        registry: &mut ReloadableRegistry<T>,
        order: &PackOrder,
        packs: &[DataPack],
        parse_entry: F,
    ) -> Result<ReloadReport, ReloadTxError>
    where
        F: FnMut(ResourceCategory, &str, &str) -> Result<T, String>,
    {
        if self.state != ReloadTxState::Planned {
            return Err(ReloadTxError::AlreadyFinalized(self.state));
        }
        if registry.generation() != self.plan.from_generation {
            self.state = ReloadTxState::RolledBack;
            return Err(ReloadTxError::StaleGeneration {
                expected: self.plan.from_generation,
                found: registry.generation(),
            });
        }
        match registry.reload(order, packs, parse_entry) {
            Ok(report) => {
                self.state = ReloadTxState::Committed;
                Ok(report)
            }
            Err(err) => {
                self.state = ReloadTxState::RolledBack;
                Err(ReloadTxError::DataPack(err))
            }
        }
    }

    /// 显式放弃并回滚尚未提交的事务，返回捕获的回滚快照。
    pub fn rollback(&mut self) -> Result<&RollbackSnapshot<T>, ReloadTxError> {
        if self.state != ReloadTxState::Planned {
            return Err(ReloadTxError::AlreadyFinalized(self.state));
        }
        self.state = ReloadTxState::RolledBack;
        Ok(&self.rollback)
    }
}
