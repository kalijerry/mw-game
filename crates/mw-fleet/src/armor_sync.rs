//! 载具稀疏装甲权威增量同步跟踪器、编解码包装与幂等应用。
//!
//! 针对 S08 `solver.rs` 中 `state_sig` 仅比较脏集合长度的问题（`rev-3693`）：
//! 1. [`ArmorSyncTracker::drain_delta`] 在抽出差值后立即调用 [`ArmorState::clear_dirty`]，
//!    确保下一物理步从零脏集合长度起算；
//! 2. 跟踪器维护独立单调递增同步序号 `sync_rev` 与上次已下发的量化快照基线，
//!    即使外部尚未清空脏标记或同一格/缝连续加深导致 `state.rev` 未变，也绝不漏更。
mod fleet;

use crate::seen::ArmorDeltaView;
use mw_armor::codec::{decode_delta, encode_delta};
use mw_armor::config::ArmorBudgetConfig;
use mw_armor::delta::{apply_delta, build_full_snapshot, ArmorDelta, SeamDeltaEntry};
use mw_armor::state::{ArmorState, CellDamage};
use mw_armor::types::{ArmorError, LocalCell, SeamId};
use mw_space_store::SpaceKey;
use std::collections::{BTreeMap, BTreeSet};

/// 单辆载具的权威装甲增量同步跟踪器（维护独立单调 `sync_rev` 与已下发量化基线）。
#[derive(Clone, Debug, Default)]
pub struct ArmorSyncTracker {
    sync_rev: u64,
    last_cells: BTreeMap<LocalCell, CellDamage>,
    last_seams: BTreeMap<SeamId, SeamDeltaEntry>,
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

    /// 从可变 [`ArmorState`] 抽取量化增量快照并立即清空脏标记集合。
    ///
    /// 若载具完好且与基线一致，返回 `None`（零冗余增量帧）。
    pub fn drain_delta(&mut self, state: &mut ArmorState) -> Option<ArmorDelta> {
        let delta = self.diff_and_commit(state);
        state.clear_dirty();
        delta
    }

    /// 从只读 [`ArmorState`] 抽取量化增量快照（适配仅暴露只读引用的物理接口）。
    ///
    /// 通过直接比对量化后的格/缝基线，即使 `dirty` 未清空或 `state.rev` 停滞也能可靠出包。
    pub fn poll_delta(&mut self, state: &ArmorState) -> Option<ArmorDelta> {
        self.diff_and_commit(state)
    }

    /// 构造供后加入客户端衔接增量流的全量稀疏快照。
    ///
    /// 若载具完好无损且从未有过同步修订号，返回 `None`。
    pub fn full_snapshot(&mut self, state: &ArmorState) -> Option<ArmorDelta> {
        if state.is_clean() && self.sync_rev == 0 {
            return None;
        }
        if self.sync_rev == 0 {
            self.sync_rev = state.rev().max(1);
        }
        let mut snap = build_full_snapshot(state);
        snap.rev = self.sync_rev;
        self.last_cells = state.cells().clone();
        self.last_seams = snapshot_seams(state);
        self.force_full = false;
        Some(snap)
    }

    fn diff_and_commit(&mut self, state: &ArmorState) -> Option<ArmorDelta> {
        let now_seams = snapshot_seams(state);
        if self.force_full {
            self.sync_rev = self.sync_rev.max(state.rev()).saturating_add(1);
            let mut snap = build_full_snapshot(state);
            snap.rev = self.sync_rev;
            self.last_cells = state.cells().clone();
            self.last_seams = now_seams;
            self.force_full = false;
            return Some(snap);
        }
        let changed_cells = diff_cells(&self.last_cells, state.cells());
        let changed_seams = diff_seams(&self.last_seams, &now_seams);
        if changed_cells.is_empty() && changed_seams.is_empty() {
            return None;
        }
        self.sync_rev = self.sync_rev.max(state.rev()).saturating_add(1);
        self.last_cells = state.cells().clone();
        self.last_seams = now_seams;
        Some(ArmorDelta {
            rev: self.sync_rev,
            is_full: false,
            cells: changed_cells,
            seams: changed_seams,
        })
    }
}

/// 挂接在 `Fleet` 上的单车稀疏装甲持久化与同步记录。
#[derive(Clone, Debug, Default)]
pub(crate) struct ArmorRecord {
    pub(super) state: ArmorState,
    pub(super) tracker: ArmorSyncTracker,
    pub(super) unknown_raw: Option<Vec<u8>>,
}

impl ArmorRecord {
    pub(crate) fn from_restored(state: ArmorState) -> Self {
        let tracker = ArmorSyncTracker::from_restored(&state);
        Self {
            state,
            tracker,
            unknown_raw: None,
        }
    }

    pub(crate) fn from_unknown(raw: Vec<u8>) -> Self {
        Self {
            state: ArmorState::new(),
            tracker: ArmorSyncTracker::new(),
            unknown_raw: Some(raw),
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
///
/// 重复包或乱序旧包（`delta.rev <= state.rev()`）将被安全忽略并返回 `false`。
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

fn snapshot_seams(state: &ArmorState) -> BTreeMap<SeamId, SeamDeltaEntry> {
    let mut ids = BTreeSet::new();
    ids.extend(state.seam_damages().keys().copied());
    ids.extend(state.severed_seams().iter().copied());
    ids.extend(state.patch_anchors().keys().copied());
    let mut out = BTreeMap::new();
    for seam_id in ids {
        out.insert(
            seam_id,
            SeamDeltaEntry {
                seam_id,
                damage_q: state.seam_damage_q(seam_id),
                severed: state.is_seam_severed(seam_id),
                efficiency_override: state.seam_efficiency_override(seam_id),
                patch_anchor: state.patch_anchor_for(seam_id),
            },
        );
    }
    out
}

fn diff_cells(
    prev: &BTreeMap<LocalCell, CellDamage>,
    now: &BTreeMap<LocalCell, CellDamage>,
) -> Vec<(LocalCell, CellDamage)> {
    let mut ids = BTreeSet::new();
    ids.extend(prev.keys().copied());
    ids.extend(now.keys().copied());
    let mut out = Vec::new();
    for cell in ids {
        let p = prev.get(&cell).copied().unwrap_or_default();
        let n = now.get(&cell).copied().unwrap_or_default();
        if p != n {
            out.push((cell, n));
        }
    }
    out
}

fn diff_seams(
    prev: &BTreeMap<SeamId, SeamDeltaEntry>,
    now: &BTreeMap<SeamId, SeamDeltaEntry>,
) -> Vec<SeamDeltaEntry> {
    let mut ids = BTreeSet::new();
    ids.extend(prev.keys().copied());
    ids.extend(now.keys().copied());
    let mut out = Vec::new();
    for id in ids {
        if prev.get(&id) != now.get(&id) {
            out.push(now.get(&id).copied().unwrap_or(SeamDeltaEntry {
                seam_id: id,
                damage_q: 0,
                severed: false,
                efficiency_override: None,
                patch_anchor: None,
            }));
        }
    }
    out
}
