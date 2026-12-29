//! `MWU1` 载具查询帧中的权威装甲量化增量与全量快照编解码。
//!
//! - 先校验条数与单条字节上限再分配；
//! - 解码阶段通过 `mw_fleet::unpack_armor_delta` 严格校验 `MWAD` 魔数、版本、
//!   有限浮点、规范序、尾随字节与元数据一致性；
//! - 完好载具不生成任何条目（空列表仅编码 4 字节计数 `0`）。
use crate::authority::vehicle_query::forms::{count, flag};
use mw_fleet::{unpack_armor_delta, ArmorDeltaView};
use mw_save::{Reader, Writer};

/// 单帧最多携带多少条载具装甲增量或全量快照。
pub(super) const MAX_ARMOR_DELTAS: usize = super::wire::MAX_VEHICLES;
/// 单条装甲增量或全量快照负载的最大字节数。
pub(super) const MAX_ARMOR_DELTA_BYTES: usize = 128 * 1024;

/// 编码本帧携带的装甲增量快照列表（按剩余帧字节预算保护上限，避免静默超出 `MAX_FRAME`）。
pub(super) fn encode_armor_deltas(w: &mut Writer, deltas: &[ArmorDeltaView], budget_bytes: usize) {
    let mut kept: Vec<&ArmorDeltaView> = Vec::with_capacity(deltas.len().min(MAX_ARMOR_DELTAS));
    let mut used = 4usize;
    for d in deltas.iter().take(MAX_ARMOR_DELTAS) {
        // 单条超出接收上限时仍须交付船身、姿态和其他载具的装甲。
        if d.payload.len() > MAX_ARMOR_DELTA_BYTES {
            continue;
        }
        let entry_len = 4 + 8 + 1 + 4 + d.payload.len();
        if used.saturating_add(entry_len) > budget_bytes {
            break;
        }
        used = used.saturating_add(entry_len);
        kept.push(d);
    }
    w.u32(kept.len() as u32);
    for d in kept {
        w.u32(d.key)
            .u64(d.rev)
            .u8(u8::from(d.is_full))
            .bytes(&d.payload);
    }
}

/// 解码并严格校验本帧携带的装甲增量快照列表。
pub(super) fn read_armor_deltas(r: &mut Reader<'_>) -> Result<Vec<ArmorDeltaView>, String> {
    let total = count(r, MAX_ARMOR_DELTAS)?;
    if total == 0 {
        return Ok(Vec::new());
    }
    let budget = mw_fleet::armor_budget(1 << 21);
    let mut out = Vec::with_capacity(total);
    for _ in 0..total {
        let key = r.u32()?;
        let rev = r.u64()?;
        let is_full = flag(r)?;
        let payload = r.bytes()?;
        if payload.len() > MAX_ARMOR_DELTA_BYTES {
            return Err("装甲增量负载超过上限".into());
        }
        let view = ArmorDeltaView {
            key,
            rev,
            is_full,
            payload: payload.to_vec(),
        };
        unpack_armor_delta(&view, &budget).map_err(|e| format!("装甲增量负载非法: {e}"))?;
        out.push(view);
    }
    Ok(out)
}
