//! 从 `armor_sync` 拆出：`state`、`unknown_raw`、`apply_armor_delta` 等。

use super::*;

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

pub(super) fn full_at_rev(state: &ArmorState, rev: u64) -> ArmorDelta {
    let mut snap = build_full_snapshot(state);
    snap.rev = rev;
    snap
}

pub(super) fn snapshot_seams(state: &ArmorState) -> BTreeMap<SeamId, SeamDeltaEntry> {
    build_full_snapshot(state)
        .seams
        .into_iter()
        .map(|entry| (entry.seam_id, entry))
        .collect()
}

pub(super) fn diff_cells(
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

pub(super) fn diff_seams(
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

impl ArmorRecord {
    pub(crate) fn state(&self) -> &ArmorState {
        &self.state
    }

    pub(crate) fn unknown_raw(&self) -> Option<&[u8]> {
        self.unknown_raw.as_deref()
    }
}
