//! 实体增量批次（生成、移动、载荷更新、销毁）的载荷编解码。

use crate::{
    codec::{bytes, coords, put, Input},
    WireError,
    WireError::*,
};
use mw_world::Coord;

/// 单条实体增量操作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntityOp {
    /// 生成实体。
    Spawn {
        /// 实体唯一编号。
        id: u64,
        /// 实体类型编号。
        kind: u16,
        /// 实体坐标（`[x, y, z]`）。
        pos: [Coord; 3],
        /// 实体初始自定义载荷。
        data: Vec<u8>,
    },
    /// 更新实体坐标。
    Move {
        /// 实体唯一编号。
        id: u64,
        /// 新坐标（`[x, y, z]`）。
        pos: [Coord; 3],
    },
    /// 更新实体自定义载荷。
    Data {
        /// 实体唯一编号。
        id: u64,
        /// 新的自定义载荷。
        data: Vec<u8>,
    },
    /// 移除实体。
    Despawn {
        /// 实体唯一编号。
        id: u64,
    },
}
/// 一批带基准与目标修订号的实体增量。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityDelta {
    /// 增量适用的基准修订号。
    pub base_rev: u64,
    /// 应用增量后的新修订号（须大于 `base_rev`）。
    pub new_rev: u64,
    /// 按应用顺序排列的实体操作列表。
    pub ops: Vec<EntityOp>,
}

/// 将 [`EntityDelta`] 编码为规范变长整数载荷。
pub fn encode_entities(d: &EntityDelta) -> Vec<u8> {
    let mut out = Vec::new();
    for n in [d.base_rev, d.new_rev, d.ops.len() as u64] {
        put(&mut out, n)
    }
    for op in &d.ops {
        match op {
            EntityOp::Spawn {
                id,
                kind,
                pos,
                data,
            } => {
                out.push(0);
                put(&mut out, *id);
                put(&mut out, (*kind).into());
                coords(&mut out, *pos);
                bytes(&mut out, data);
            }
            EntityOp::Move { id, pos } => {
                out.push(1);
                put(&mut out, *id);
                coords(&mut out, *pos);
            }
            EntityOp::Data { id, data } => {
                out.push(2);
                put(&mut out, *id);
                bytes(&mut out, data);
            }
            EntityOp::Despawn { id } => {
                out.push(3);
                put(&mut out, *id);
            }
        }
    }
    out
}
/// 解码实体增量载荷，校验修订号递增、操作标签与尾部无多余字节。
pub fn decode_entities(payload: &[u8]) -> Result<EntityDelta, WireError> {
    let mut input = Input::new(payload)?;
    let base_rev = input.num()?;
    let new_rev = input.next_rev(base_rev)?;
    let count = input.small()? as usize;
    if count > input.0.len() / 2 {
        return Err(Truncated);
    }
    let mut ops = Vec::new();
    for _ in 0..count {
        let tag = input.byte()?;
        let id = input.num()?;
        ops.push(match tag {
            0 => EntityOp::Spawn {
                id,
                kind: input.num()?.try_into().map_err(|_| BadVarint)?,
                pos: input.coords()?,
                data: input.bytes()?.to_vec(),
            },
            1 => EntityOp::Move {
                id,
                pos: input.coords()?,
            },
            2 => EntityOp::Data {
                id,
                data: input.bytes()?.to_vec(),
            },
            3 => EntityOp::Despawn { id },
            _ => return Err(BadKind(tag)),
        })
    }
    input.end()?;
    Ok(EntityDelta {
        base_rev,
        new_rev,
        ops,
    })
}
