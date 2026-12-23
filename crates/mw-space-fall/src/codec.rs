//! 空间下落体与待查队列的确定性二进制存档编解码（v1）。
//!
//! 方块使用稳定名称表编码（不依赖运行期 `BlockId` 数值），读档后完整保留位置、速度、
//! 停稳进度与队列成员，不引入额外冲量。
use crate::codec_io::{
    put_f64, put_i32, put_pos, put_u16, put_u32, put_u64, take_bounded_len, take_pos, Reader,
};
use crate::math::all_finite;
use crate::sim::SpaceFall;
use crate::trigger::SpaceQueue;
use crate::types::{BodyCell, CodecError, FallingBody, MAX_CLUSTER_CELLS};
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockRegistry};
use std::collections::BTreeMap;

/// 存档格式魔数。
const MAGIC: &[u8; 4] = b"MWSF";
/// 当前存档格式版本号。
pub const CODEC_VERSION: u16 = 1;
/// 单个存档允许解码的最大空间/物体/队列条目数，防恶意字节放大内存。
const MAX_ITEMS: usize = 65_536;

/// 将 [`SpaceFall`] 状态编码为确定性 v1 字节流。
///
/// # Errors
///
/// 存在非有限浮点、无效方块编号或超出编码上限时返回 [`CodecError`]。
pub fn encode_v1(state: &SpaceFall, reg: &dyn BlockRegistry) -> Result<Vec<u8>, CodecError> {
    let mut palette: Vec<String> = Vec::new();
    let mut by_name: BTreeMap<String, u32> = BTreeMap::new();
    for body in state.bodies.values() {
        if !all_finite(body.pos) || !all_finite(body.vel) {
            return Err(CodecError::InvalidData(
                "下落体位姿或速度包含非有限值".into(),
            ));
        }
        if body.cells.is_empty() || body.cells.len() > MAX_CLUSTER_CELLS {
            return Err(CodecError::InvalidData("下落体方块数量非法".into()));
        }
        for c in &body.cells {
            let name = reg
                .def(c.block)
                .map(|d| d.name.clone())
                .ok_or_else(|| CodecError::UnknownBlock(format!("id:{}", c.block.0)))?;
            if let std::collections::btree_map::Entry::Vacant(slot) = by_name.entry(name.clone()) {
                let idx = u32::try_from(palette.len())
                    .map_err(|_| CodecError::InvalidData("方块名表过大".into()))?;
                palette.push(name);
                slot.insert(idx);
            }
        }
    }

    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u16(&mut out, CODEC_VERSION);
    put_u64(&mut out, state.next_id);

    put_u32(&mut out, u32::try_from(palette.len()).unwrap_or(u32::MAX));
    for name in &palette {
        let bytes = name.as_bytes();
        put_u16(
            &mut out,
            u16::try_from(bytes.len())
                .map_err(|_| CodecError::InvalidData("方块名称过长".into()))?,
        );
        out.extend_from_slice(bytes);
    }

    put_u32(
        &mut out,
        u32::try_from(state.bodies.len())
            .map_err(|_| CodecError::InvalidData("下落体数量超限".into()))?,
    );
    for body in state.bodies.values() {
        put_u64(&mut out, body.id);
        put_u32(&mut out, body.host.0);
        for v in body.pos {
            put_f64(&mut out, v);
        }
        for v in body.vel {
            put_f64(&mut out, v);
        }
        put_u16(&mut out, body.rest_steps);
        match body.last_normal {
            Some([nx, ny, nz]) => {
                out.push(1);
                out.push(nx as i8 as u8);
                out.push(ny as i8 as u8);
                out.push(nz as i8 as u8);
            }
            None => out.push(0),
        }
        put_u32(&mut out, body.cells.len() as u32);
        for c in &body.cells {
            for d in c.offset {
                put_i32(&mut out, d);
            }
            let name = &reg.def(c.block).expect("validated above").name;
            put_u32(&mut out, by_name[name]);
        }
    }

    let non_empty_queues: Vec<_> = state
        .queues
        .iter()
        .filter(|(_, q)| !q.pending.is_empty() || !q.dormant.is_empty())
        .collect();
    put_u32(&mut out, non_empty_queues.len() as u32);
    for (host, q) in non_empty_queues {
        put_u32(&mut out, host.0);
        put_u32(&mut out, q.pending.len() as u32);
        for p in &q.pending {
            put_pos(&mut out, *p);
        }
        put_u32(&mut out, q.dormant.len() as u32);
        for p in &q.dormant {
            put_pos(&mut out, *p);
        }
    }
    Ok(out)
}

/// 从 v1 字节流解码 [`SpaceFall`] 状态。
///
/// 读档后各空间时钟与参考系锚点保持空白，避免跨存档边界制造虚假冲量。
///
/// # Errors
///
/// 字节损坏、版本不兼容、浮点非法或方块表缺失对应方块时返回 [`CodecError`]。
pub fn decode_v1(bytes: &[u8], reg: &dyn BlockRegistry) -> Result<SpaceFall, CodecError> {
    let mut r = Reader::new(bytes);
    if r.take_slice(4)? != MAGIC {
        return Err(CodecError::BadHeader);
    }
    let version = r.take_u16()?;
    if version != CODEC_VERSION {
        return Err(CodecError::UnsupportedVersion(version));
    }
    let next_id = r.take_u64()?;
    let pal_len = take_bounded_len(&mut r, MAX_ITEMS)?;
    let mut palette: Vec<BlockId> = Vec::with_capacity(pal_len);
    for _ in 0..pal_len {
        let len = usize::from(r.take_u16()?);
        let raw = r.take_slice(len)?;
        let name = std::str::from_utf8(raw)
            .map_err(|_| CodecError::InvalidData("方块名不是有效 UTF-8".into()))?;
        let id = reg
            .lookup(name)
            .ok_or_else(|| CodecError::UnknownBlock(name.to_owned()))?;
        palette.push(id);
    }

    let mut state = SpaceFall::new();
    state.next_id = next_id.max(1);

    let body_len = take_bounded_len(&mut r, MAX_ITEMS)?;
    for _ in 0..body_len {
        let id = r.take_u64()?;
        let host = SpaceKey(r.take_u32()?);
        let pos = [r.take_f64()?, r.take_f64()?, r.take_f64()?];
        let vel = [r.take_f64()?, r.take_f64()?, r.take_f64()?];
        if !all_finite(pos) || !all_finite(vel) {
            return Err(CodecError::InvalidData("下落体位姿或速度非有限".into()));
        }
        let rest_steps = r.take_u16()?;
        let last_normal = match r.take_u8()? {
            0 => None,
            1 => {
                let n = [
                    i32::from(r.take_u8()? as i8),
                    i32::from(r.take_u8()? as i8),
                    i32::from(r.take_u8()? as i8),
                ];
                if n.iter().map(|v| v.abs()).sum::<i32>() != 1 {
                    return Err(CodecError::InvalidData("法线不是单位轴向量".into()));
                }
                Some(n)
            }
            _ => return Err(CodecError::InvalidData("法线标记非法".into())),
        };
        let cell_len = take_bounded_len(&mut r, MAX_CLUSTER_CELLS)?;
        if cell_len == 0 {
            return Err(CodecError::InvalidData("下落体不能为空".into()));
        }
        let mut cells = Vec::with_capacity(cell_len);
        for _ in 0..cell_len {
            let offset = [r.take_i32()?, r.take_i32()?, r.take_i32()?];
            let pal_idx = r.take_u32()? as usize;
            let block = *palette
                .get(pal_idx)
                .ok_or_else(|| CodecError::InvalidData("方块名表索引越界".into()))?;
            cells.push(BodyCell { offset, block });
        }
        if state.bodies.contains_key(&id) {
            return Err(CodecError::InvalidData("重复的下落体编号".into()));
        }
        state.next_id = state.next_id.max(id.saturating_add(1));
        state.bodies.insert(
            id,
            FallingBody {
                id,
                host,
                pos,
                vel,
                cells,
                rest_steps,
                last_normal,
            },
        );
    }

    let queue_len = take_bounded_len(&mut r, MAX_ITEMS)?;
    for _ in 0..queue_len {
        let host = SpaceKey(r.take_u32()?);
        let mut q = SpaceQueue::default();
        let pending_len = take_bounded_len(&mut r, MAX_ITEMS)?;
        for _ in 0..pending_len {
            q.pending.insert(take_pos(&mut r)?);
        }
        let dormant_len = take_bounded_len(&mut r, MAX_ITEMS)?;
        for _ in 0..dormant_len {
            q.dormant.insert(take_pos(&mut r)?);
        }
        state.queues.insert(host, q);
    }

    if !r.is_empty() {
        return Err(CodecError::Truncated);
    }
    Ok(state)
}
