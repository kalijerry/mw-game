//! 世界掉落物系统二进制存档编码与解码。

use crate::codec_keyed as keyed;
use crate::system::DropsSystem;
use crate::DropCollected;
use mw_drops::Drops;
use mw_runtime::{Reader, Writer};

pub(crate) fn save_state(sys: &DropsSystem) -> Vec<u8> {
    if sys.items.is_some() {
        return keyed::save(sys);
    }
    let mut w = Writer::new();
    w.u64(sys.now_ms)
        .coord(sys.ground_y)
        .u32(sys.max_stack)
        .u64(sys.total_spawned)
        .u64(sys.total_picked)
        .u32(u32::from(sys.dirty))
        .bytes(&sys.drops.to_bytes())
        .u32(sys.queued.len() as u32);
    for ev in &sys.queued {
        w.u32(ev.item).u32(ev.count);
    }
    w.finish()
}

/// 带物品表的系统存 v4（稳定键）或 v5（含空间归属表），读档也认 v1（数字编号）；未接物品表只认 v1。
/// v2、v3 的位置是单精度，已不再读取。
pub(crate) const KEYED_VERSION: u32 = 4;
/// 在 v4 基础上追加非普通世界掉落物的 `(id, dim, space, frame)` 表。
pub(crate) const KEYED_LOC_VERSION: u32 = 5;

pub(crate) fn restore_state(
    template: &DropsSystem,
    version: u32,
    bytes: &[u8],
) -> Result<DropsSystem, String> {
    match version {
        1 => {}
        KEYED_VERSION if template.items.is_some() => return keyed::restore(template, bytes, false),
        KEYED_LOC_VERSION if template.items.is_some() => {
            return keyed::restore(template, bytes, true)
        }
        _ => return Err(format!("不支持的掉落物系统版本 {version}")),
    }
    let mut r = Reader::new(bytes);
    let now_ms = r.u64()?;
    let ground_y = r.coord()?;
    let max_stack = r.u32()?;
    if max_stack == 0 {
        return Err("掉落物存档堆叠上限不能为 0".into());
    }
    let total_spawned = r.u64()?;
    let total_picked = r.u64()?;
    let dirty_flag = r.u32()?;
    if dirty_flag > 1 {
        return Err("掉落物存档脏标记非法".into());
    }
    let drop_bytes = r.bytes()?;
    let inner_has_locs = drop_bytes
        .get(..4)
        .and_then(|s| s.try_into().ok())
        .map(u32::from_le_bytes)
        == Some(6);
    let mut drops = Drops::new();
    drops
        .restore(drop_bytes)
        .map_err(|e| format!("掉落物状态解码失败：{e}"))?;
    let q_len = r.u32()? as usize;
    let mut queued = Vec::with_capacity(q_len.min(256));
    for _ in 0..q_len {
        let item = r.u32()?;
        let count = r.u32()?;
        queued.push(DropCollected {
            drop_id: 0,
            collector_id: 0,
            from_pos: [0.0; 3],
            item,
            count,
        });
    }
    if !r.is_empty() {
        return Err("掉落物存档存在多余字节".into());
    }
    let mut sys = DropsSystem {
        now_ms,
        ground_y,
        max_stack,
        total_spawned,
        total_picked,
        dirty: dirty_flag == 1,
        drops,
        queued,
        events: crate::events::DropEvents::default(),
        items: template.items.clone(),
        field: template.field.clone(),
        space_resolver: template.space_resolver.clone(),
        sim_gate: template.sim_gate.clone(),
        fixed: template.fixed,
        rev: 0,
    };
    if !inner_has_locs {
        sys.normalize_legacy_locs();
    }
    Ok(sys)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_runtime::System;

    #[test]
    fn legacy_v1_backfills_collected_event_and_omits_event_ring() {
        let mut sys = DropsSystem::empty();
        sys.queued.push(DropCollected {
            drop_id: 9,
            collector_id: 42,
            from_pos: [1.5, 2.5, 3.5],
            item: 3,
            count: 5,
        });
        sys.events.push_collected(100, sys.queued[0]);
        let saved = sys.save();
        let restored = sys.restore(1, &saved).unwrap();
        assert_eq!(
            restored.queued,
            vec![DropCollected {
                drop_id: 0,
                collector_id: 0,
                from_pos: [0.0; 3],
                item: 3,
                count: 5,
            }]
        );
        assert_eq!(restored.events.seq(), 0);
        assert_eq!(restored.save(), saved);
    }
}
