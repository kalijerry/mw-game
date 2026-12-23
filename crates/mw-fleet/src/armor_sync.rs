//! 载具稀疏装甲权威增量同步跟踪器、编解码包装与幂等应用。
//!
//! 针对 S08 `solver.rs` 中 `state_sig` 仅比较脏集合长度的问题（`rev-3693`）及多端同步需求：
//! 1. [`ArmorSyncTracker::publish`] 抽取差值并立即调用 [`ArmorState::clear_dirty`]，
//!    维护独立单调递增 `sync_rev`、四表全量接缝基线与有界历史窗口 `history`；
//! 2. 每个客户端持有独立 `armor_rev` 游标，读取增量或全量快照绝不互相吞包，
//!    也不会由单个 newcomer 清掉其他客户端尚未消费的 `force_full`；
//! 3. 接缝基线直接复用 `mw_armor::delta::build_full_snapshot(state).seams`，
//!    完整覆盖 `damage_q`、`severed`、`efficiency_override` 与 `patch_anchor`。
mod fleet;

use crate::seen::ArmorDeltaView;
use mw_armor::codec::{decode_delta, encode_delta};
use mw_armor::config::ArmorBudgetConfig;
use mw_armor::delta::{apply_delta, build_full_snapshot, ArmorDelta, SeamDeltaEntry};
use mw_armor::state::{ArmorState, CellDamage};
use mw_armor::types::{ArmorError, LocalCell, SeamId};
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 单车保留的最近权威增量窗口长度；落后超过该窗口的客户端自动回退为全量快照。
const MAX_DELTA_HISTORY: usize = 32;

/// 单辆载具的权威装甲增量同步跟踪器（维护独立单调 `sync_rev` 与有界增量历史）。
#[derive(Clone, Debug, Default)]
pub struct ArmorSyncTracker {
    sync_rev: u64,
    last_cells: BTreeMap<LocalCell, CellDamage>,
    last_seams: BTreeMap<SeamId, SeamDeltaEntry>,
    history: VecDeque<ArmorDelta>,
    force_full: bool,
}

impl ArmorSyncTracker {
    /// 创建完好基线的同步跟踪器。
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// 按存档恢复或刚加载状态初始化跟踪器，后续变动或后加入者将下发全量替换快照。
    #[must_use]
    pub fn from_restored(state: &ArmorState) -> Self {
        let has_data = !state.is_clean() || state.rev() > 0;
        Self {
            sync_rev: state.rev(),
            last_cells: BTreeMap::new(),
            last_seams: BTreeMap::new(),
            history: VecDeque::new(),
            force_full: has_data,
        }
    }

    /// 返回当前单调同步序号。
    #[must_use]
    pub const fn sync_rev(&self) -> u64 {
        self.sync_rev
    }

    /// 标记下次同步必须发送全量替换快照（如拆分或拓扑重建后）。
    pub fn mark_force_full(&mut self) {
        self.force_full = true;
    }

    /// 对比最新状态与权威基线，若有变化则推进 `sync_rev` 并写入历史窗口。
    ///
    /// 该步骤会清空 `state` 的待消费脏标记，但不改变任何客户端的已读游标。
    pub fn publish(&mut self, state: &mut ArmorState) -> Option<&ArmorDelta> {
        let produced = self.publish_readonly(state);
        state.clear_dirty();
        produced
    }

    /// 同 [`Self::publish`]，适用于仅暴露只读 `&ArmorState` 的物理接口。
    pub fn publish_readonly(&mut self, state: &ArmorState) -> Option<&ArmorDelta> {
        let now_seams = snapshot_seams(state);
        if self.force_full {
            let next = self.sync_rev.max(state.rev()).saturating_add(1);
            let mut snap = build_full_snapshot(state);
            snap.rev = next;
            self.sync_rev = next;
            self.last_cells = state.cells().clone();
            self.last_seams = now_seams;
            self.history.clear();
            self.history.push_back(snap);
            self.force_full = false;
            return self.history.back();
        }
        let changed_cells = diff_cells(&self.last_cells, state.cells());
        let changed_seams = diff_seams(&self.last_seams, &now_seams);
        if changed_cells.is_empty() && changed_seams.is_empty() {
            return None;
        }
        let next = self.sync_rev.max(state.rev()).saturating_add(1);
        let delta = ArmorDelta {
            rev: next,
            is_full: false,
            cells: changed_cells,
            seams: changed_seams,
        };
        self.sync_rev = next;
        self.last_cells = state.cells().clone();
        self.last_seams = now_seams;
        self.history.push_back(delta);
        while self.history.len() > MAX_DELTA_HISTORY {
            self.history.pop_front();
        }
        self.history.back()
    }

    /// 只读计算某客户端（已同步修订号 `client_rev`）需要补发的增量或全量快照。
    ///
    /// 不修改 `sync_rev`、基线或 `force_full`，多客户端同波查询互不干扰。
    #[must_use]
    pub fn delta_for_client(&self, state: &ArmorState, client_rev: u64) -> Option<ArmorDelta> {
        if self.sync_rev == 0 || client_rev >= self.sync_rev {
            return None;
        }
        if client_rev == 0 {
            return Some(full_at_rev(state, self.sync_rev));
        }
        let first = self.history.front()?;
        let can_chain =
            client_rev.saturating_add(1) >= first.rev || (first.is_full && client_rev < first.rev);
        if !can_chain {
            return Some(full_at_rev(state, self.sync_rev));
        }
        let mut cells: BTreeMap<LocalCell, CellDamage> = BTreeMap::new();
        let mut seams: BTreeMap<SeamId, SeamDeltaEntry> = BTreeMap::new();
        let mut saw_any = false;
        for d in self.history.iter().filter(|d| d.rev > client_rev) {
            if d.is_full {
                return Some(full_at_rev(state, self.sync_rev));
            }
            saw_any = true;
            for &(cell, dmg) in &d.cells {
                cells.insert(cell, dmg);
            }
            for &entry in &d.seams {
                seams.insert(entry.seam_id, entry);
            }
        }
        if !saw_any {
            return Some(full_at_rev(state, self.sync_rev));
        }
        Some(ArmorDelta {
            rev: self.sync_rev,
            is_full: false,
            cells: cells.into_iter().collect(),
            seams: seams.into_values().collect(),
        })
    }

    /// 从可变 [`ArmorState`] 抽取量化增量快照并立即清空脏标记集合。
    pub fn drain_delta(&mut self, state: &mut ArmorState) -> Option<ArmorDelta> {
        self.publish(state).cloned()
    }

    /// 从只读 [`ArmorState`] 抽取量化增量快照（适配仅暴露只读引用的物理接口）。
    pub fn poll_delta(&mut self, state: &ArmorState) -> Option<ArmorDelta> {
        self.publish_readonly(state).cloned()
    }

    /// 构造供后加入客户端衔接增量流的全量稀疏快照。
    ///
    /// 若存在尚未发布的变更或 `force_full`，先推进 `sync_rev` 写入历史窗口，
    /// 确保既有客户端仍可拿到更新；完好载具返回 `None`。
    pub fn full_snapshot(&mut self, state: &ArmorState) -> Option<ArmorDelta> {
        self.publish_readonly(state);
        if state.is_clean() && self.sync_rev == 0 {
            return None;
        }
        if self.sync_rev == 0 {
            self.sync_rev = state.rev().max(1);
        }
        Some(full_at_rev(state, self.sync_rev))
    }
}

/// 挂接在 `Fleet` 上的单车稀疏装甲持久化与同步记录。
#[derive(Clone, Debug, Default)]
pub(crate) struct ArmorRecord {
    pub(super) state: ArmorState,
    pub(super) tracker: ArmorSyncTracker,
    pub(super) unknown_raw: Option<Vec<u8>>,
    /// 各客户端（以 `client_id` 标识）已下发的权威 `sync_rev` 游标。
    pub(super) client_revs: BTreeMap<u64, u64>,
}

impl ArmorRecord {
    pub(crate) fn from_restored(state: ArmorState) -> Self {
        let tracker = ArmorSyncTracker::from_restored(&state);
        Self {
            state,
            tracker,
            unknown_raw: None,
            client_revs: BTreeMap::new(),
        }
    }

    pub(crate) fn from_unknown(raw: Vec<u8>) -> Self {
        Self {
            state: ArmorState::new(),
            tracker: ArmorSyncTracker::new(),
            unknown_raw: Some(raw),
            client_revs: BTreeMap::new(),
        }
    }

    pub(crate) fn state(&self) -> &ArmorState {
        &self.state
    }

    pub(crate) fn unknown_raw(&self) -> Option<&[u8]> {
        self.unknown_raw.as_deref()
    }
}

/// 幂等应用权威 [`ArmorDelta`] 到客户端镜像 [`ArmorState`]。
pub fn apply_armor_delta(state: &mut ArmorState, delta: &ArmorDelta) -> bool {
    apply_delta(state, delta)
}

/// 将 [`ArmorDelta`] 编码为适合联机发送的 [`ArmorDeltaView`]。
#[must_use]
pub fn pack_armor_delta(key: SpaceKey, delta: &ArmorDelta) -> ArmorDeltaView {
    ArmorDeltaView {
        key: key.0,
        rev: delta.rev,
        is_full: delta.is_full,
        payload: encode_delta(delta),
    }
}

/// 解码并校验线上的 [`ArmorDeltaView`] 紧凑字节流。
///
/// # Errors
///
/// 负载截断、版本不匹配、头字段与负载不一致、非有限浮点或超限时返回 [`ArmorError::Codec`]。
pub fn unpack_armor_delta(
    view: &ArmorDeltaView,
    budget: &ArmorBudgetConfig,
) -> Result<ArmorDelta, ArmorError> {
    let delta = decode_delta(&view.payload, budget)?;
    if delta.rev != view.rev || delta.is_full != view.is_full {
        return Err(ArmorError::Codec("装甲增量视图元数据与负载不一致".into()));
    }
    Ok(delta)
}

fn full_at_rev(state: &ArmorState, rev: u64) -> ArmorDelta {
    let mut snap = build_full_snapshot(state);
    snap.rev = rev;
    snap
}

fn snapshot_seams(state: &ArmorState) -> BTreeMap<SeamId, SeamDeltaEntry> {
    build_full_snapshot(state)
        .seams
        .into_iter()
        .map(|entry| (entry.seam_id, entry))
        .collect()
}

fn diff_cells(
    prev: &BTreeMap<LocalCell, CellDamage>,
    now: &BTreeMap<LocalCell, CellDamage>,
) -> Vec<(LocalCell, CellDamage)> {
    let ids: BTreeSet<LocalCell> = prev.keys().chain(now.keys()).copied().collect();
    ids.into_iter()
        .filter_map(|c| {
            let (p, n) = (
                prev.get(&c).copied().unwrap_or_default(),
                now.get(&c).copied().unwrap_or_default(),
            );
            (p != n).then_some((c, n))
        })
        .collect()
}

fn diff_seams(
    prev: &BTreeMap<SeamId, SeamDeltaEntry>,
    now: &BTreeMap<SeamId, SeamDeltaEntry>,
) -> Vec<SeamDeltaEntry> {
    let ids: BTreeSet<SeamId> = prev.keys().chain(now.keys()).copied().collect();
    ids.into_iter()
        .filter(|id| prev.get(id) != now.get(id))
        .map(|id| {
            now.get(&id).copied().unwrap_or(SeamDeltaEntry {
                seam_id: id,
                damage_q: 0,
                severed: false,
                efficiency_override: None,
                patch_anchor: None,
            })
        })
        .collect()
}
