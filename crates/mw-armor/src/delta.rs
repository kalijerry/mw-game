//! 服务端权威量化增量快照 [`ArmorDelta`] 与幂等应用。
//!
//! 仅同步量化后的稀疏损伤与断缝/维修变更，免疫跨平台浮点漂移并支持后加入客户端全量同步。
//! 所有条目均保持确定性规范序（局部格按坐标字典序，接缝按 [`SeamId`] 升序），
//! 重复或乱序的修订号 `rev` 会被安全忽略。
use crate::state::{ArmorState, CellDamage};
use crate::types::{AnchorId, LocalCell, SeamId};
use std::collections::BTreeSet;

/// 单条接缝的量化增量状态记录。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SeamDeltaEntry {
    /// 接缝标识。
    pub seam_id: SeamId,
    /// 量化不可逆损伤值。
    pub damage_q: u16,
    /// 是否已完全断开。
    pub severed: bool,
    /// 可选的战地焊接效率覆盖值。
    pub efficiency_override: Option<f32>,
    /// 可选的战地补丁止裂锚点。
    pub patch_anchor: Option<AnchorId>,
}

/// 面向联机下发的服务端权威量化增量快照。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArmorDelta {
    /// 单调递增权威修订号（用于去重与乱序保护）。
    pub rev: u64,
    /// 是否为全量替换快照（用于后加入客户端初始同步）。
    pub is_full: bool,
    /// 变更的稀疏格损伤条目（按坐标字典序）。
    pub cells: Vec<(LocalCell, CellDamage)>,
    /// 变更的接缝状态条目（按 [`SeamId`] 升序）。
    pub seams: Vec<SeamDeltaEntry>,
}

/// 从脏标记集合构造增量快照（不清空脏标记，由调用方在下发后调用 [`ArmorState::clear_dirty`]）。
#[must_use]
pub fn build_delta(state: &ArmorState) -> ArmorDelta {
    let cells = state
        .dirty_cells
        .iter()
        .map(|&cell| (cell, state.cells.get(&cell).copied().unwrap_or_default()))
        .collect();
    let seams = state
        .dirty_seams
        .iter()
        .map(|&seam_id| seam_entry_for(state, seam_id))
        .collect();
    ArmorDelta {
        rev: state.rev,
        is_full: false,
        cells,
        seams,
    }
}

/// 从完整稀疏侧车构造全量同步快照（用于后加入客户端初始同步）。
#[must_use]
pub fn build_full_snapshot(state: &ArmorState) -> ArmorDelta {
    let cells = state
        .cells
        .iter()
        .map(|(&cell, &damage)| (cell, damage))
        .collect();
    let seams = collect_seam_entries(state);
    ArmorDelta {
        rev: state.rev,
        is_full: true,
        cells,
        seams,
    }
}

/// 将权威增量幂等应用到客户端镜像状态。
///
/// 若 `delta.rev <= state.rev`（重复包或乱序旧包），直接忽略并返回 `false`。
/// 全量快照会先清空原有运行期损伤状态再按快照重建；增量差值仅覆写变更条目。
/// 直接更新内部字段以避免污染镜像状态的待发送脏标记集合。
pub fn apply_delta(state: &mut ArmorState, delta: &ArmorDelta) -> bool {
    if delta.rev <= state.rev {
        return false;
    }

    if delta.is_full {
        state.active = false;
        state.cells.clear();
        state.seam_damage_q.clear();
        state.seam_efficiency_override.clear();
        state.severed_seams.clear();
        state.buckled_strips.clear();
        state.pending_unzip.clear();
        state.patch_anchors.clear();
        state.dirty_cells.clear();
        state.dirty_seams.clear();
    }

    for &(cell, damage) in &delta.cells {
        if damage.is_zero() {
            state.cells.remove(&cell);
        } else {
            state.cells.insert(cell, damage);
            state.active = true;
        }
    }

    for &entry in &delta.seams {
        apply_seam_entry(state, entry);
    }

    state.rev = delta.rev;
    true
}

/// 收集状态中所有涉及接缝的规范序合并条目（按 [`SeamId`] 升序）。
pub(crate) fn collect_seam_entries(state: &ArmorState) -> Vec<SeamDeltaEntry> {
    let mut ids = BTreeSet::new();
    ids.extend(state.seam_damage_q.keys().copied());
    ids.extend(state.severed_seams.iter().copied());
    ids.extend(state.seam_efficiency_override.keys().copied());
    ids.extend(state.patch_anchors.keys().copied());
    ids.into_iter()
        .map(|seam_id| seam_entry_for(state, seam_id))
        .collect()
}

fn seam_entry_for(state: &ArmorState, seam_id: SeamId) -> SeamDeltaEntry {
    SeamDeltaEntry {
        seam_id,
        damage_q: state.seam_damage_q(seam_id),
        severed: state.is_seam_severed(seam_id),
        efficiency_override: state.seam_efficiency_override(seam_id),
        patch_anchor: state.patch_anchor_for(seam_id),
    }
}

pub(crate) fn apply_seam_entry(state: &mut ArmorState, entry: SeamDeltaEntry) {
    if entry.damage_q == 0 {
        state.seam_damage_q.remove(&entry.seam_id);
    } else {
        state.seam_damage_q.insert(entry.seam_id, entry.damage_q);
        state.active = true;
    }

    if entry.severed {
        state.severed_seams.insert(entry.seam_id);
        state.active = true;
    } else {
        state.severed_seams.remove(&entry.seam_id);
    }

    match entry.efficiency_override {
        Some(eta) => {
            state.seam_efficiency_override.insert(entry.seam_id, eta);
        }
        None => {
            state.seam_efficiency_override.remove(&entry.seam_id);
        }
    }

    match entry.patch_anchor {
        Some(anchor) => {
            state.patch_anchors.insert(entry.seam_id, anchor);
        }
        None => {
            state.patch_anchors.remove(&entry.seam_id);
        }
    }
}

pub(crate) fn take_bytes<const N: usize>(
    bytes: &[u8],
    pos: &mut usize,
) -> Result<[u8; N], crate::types::ArmorError> {
    let end = pos
        .checked_add(N)
        .ok_or_else(|| crate::types::ArmorError::Codec("偏移溢出".into()))?;
    let slice = bytes
        .get(*pos..end)
        .ok_or_else(|| crate::types::ArmorError::Codec("输入字节截断".into()))?;
    *pos = end;
    slice
        .try_into()
        .map_err(|_| crate::types::ArmorError::Codec("输入字节截断".into()))
}

pub(crate) fn read_cell_entries(
    bytes: &[u8],
    pos: &mut usize,
    count: usize,
) -> Result<Vec<(LocalCell, CellDamage)>, crate::types::ArmorError> {
    let err = |m: &str| crate::types::ArmorError::Codec(m.into());
    let (mut out, mut prev) = (Vec::with_capacity(count), None);
    for _ in 0..count {
        let cell = [
            i32::from_le_bytes(take_bytes(bytes, pos)?),
            i32::from_le_bytes(take_bytes(bytes, pos)?),
            i32::from_le_bytes(take_bytes(bytes, pos)?),
        ];
        if prev.is_some_and(|p| cell <= p) {
            return Err(err("LocalCell 重复或乱序"));
        }
        prev = Some(cell);
        let flags = take_bytes::<1>(bytes, pos)?[0];
        if flags > 1 {
            return Err(err("格标志非法"));
        }
        let dent_q = i16::from_le_bytes(take_bytes(bytes, pos)?);
        let strain_q = u16::from_le_bytes(take_bytes(bytes, pos)?);
        let mut normal_offset = [0.0; 3];
        if flags == 1 {
            for slot in &mut normal_offset {
                *slot = f32::from_le_bytes(take_bytes(bytes, pos)?);
            }
            if !normal_offset.iter().all(|v| v.is_finite()) {
                return Err(err("法线含非有限浮点"));
            }
        }
        out.push((
            cell,
            CellDamage {
                dent_q,
                strain_q,
                normal_offset,
            },
        ));
    }
    Ok(out)
}

pub(crate) fn read_seam_entries(
    bytes: &[u8],
    pos: &mut usize,
    count: usize,
    max_id: u64,
) -> Result<Vec<SeamDeltaEntry>, crate::types::ArmorError> {
    let err = |m: &str| crate::types::ArmorError::Codec(m.into());
    let (mut out, mut prev) = (Vec::with_capacity(count), None);
    for _ in 0..count {
        let seam_id = SeamId(u32::from_le_bytes(take_bytes(bytes, pos)?));
        if u64::from(seam_id.0) >= max_id {
            return Err(err("seam_id 越界"));
        }
        if prev.is_some_and(|p| seam_id <= p) {
            return Err(err("seam_id 重复或乱序"));
        }
        prev = Some(seam_id);
        let f = take_bytes::<1>(bytes, pos)?[0];
        if (f & !0b1111) != 0 {
            return Err(err("接缝标志非法"));
        }
        let damage_q = if (f & 2) != 0 {
            let q = u16::from_le_bytes(take_bytes(bytes, pos)?);
            if q == 0 {
                return Err(err("接缝损伤标志与零值矛盾"));
            }
            q
        } else {
            0
        };
        let efficiency_override = if (f & 4) != 0 {
            let eta = f32::from_le_bytes(take_bytes(bytes, pos)?);
            if !eta.is_finite() || !(0.0..=1.0).contains(&eta) {
                return Err(err("接缝效率非法"));
            }
            Some(eta)
        } else {
            None
        };
        let patch_anchor = ((f & 8) != 0)
            .then(|| take_bytes(bytes, pos).map(|b| AnchorId(u32::from_le_bytes(b))))
            .transpose()?;
        out.push(SeamDeltaEntry {
            seam_id,
            damage_q,
            severed: (f & 1) != 0,
            efficiency_override,
            patch_anchor,
        });
    }
    Ok(out)
}
