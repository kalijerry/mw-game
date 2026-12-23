//! `MWU1` 载具查询帧中的权威装甲量化增量与全量快照编解码。
//!
//! - 先校验条数与单条字节上限再分配；
//! - 解码阶段通过 `mw_fleet::unpack_armor_delta` 严格校验 `MWAD` 魔数、版本、
//!   有限浮点、规范序、尾随字节与元数据一致性；
//! - 完好载具不生成任何条目（空列表仅编码 4 字节计数 `0`）。
use crate::authority::vehicle_query::forms::{count, flag};
use mw_fleet::{unpack_armor_delta, ArmorBudgetConfig, ArmorDeltaView};
use mw_save::{Reader, Writer};

/// 单帧最多携带多少条载具装甲增量或全量快照。
pub(super) const MAX_ARMOR_DELTAS: usize = super::wire::MAX_VEHICLES;
/// 单条装甲增量或全量快照负载的最大字节数。
pub(super) const MAX_ARMOR_DELTA_BYTES: usize = 128 * 1024;

/// 编码本帧携带的装甲增量快照列表。
pub(super) fn encode_armor_deltas(w: &mut Writer, deltas: &[ArmorDeltaView]) {
    let list = &deltas[..deltas.len().min(MAX_ARMOR_DELTAS)];
    w.u32(list.len() as u32);
    for d in list {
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
    let budget = ArmorBudgetConfig::default();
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
