//! `MWA3` 编码。小端。服务端按区块增量写入并用这里的精确大小控制预算。

use super::msg::*;
use crate::coords::put_chunk;
use crate::sync::{PartEvent, PartPose, PartTracked};
use mw_wire::WireActorDelta as D;
use mw_world::{hash_bits, ChunkPos, CHUNK_SIZE};
mod encode_chunk_ops;
pub use encode_chunk_ops::encode_chunk;
pub use encode_chunk_ops::encode_head;
#[cfg(test)]
pub use encode_chunk_ops::encode_reply;
pub use encode_chunk_ops::table_bytes;

/// 一个区块的边长，毫米。
pub(super) const CHUNK_MM: i64 = CHUNK_SIZE as i64 * 1000;

pub(super) const TAG_SPAWN: u8 = 0;
pub(super) const TAG_MOVE: u8 = 1;
pub(super) const TAG_REMOVE: u8 = 2;

/// 一个快照实体的编码字节数。
pub const ENTITY_BYTES: usize = 8 + 8 + 8 + 4 + 28;
/// `Current` 负载（含种类字节）的编码字节数。
pub const CURRENT_PAYLOAD: usize = 1 + 24;
/// `Frames` 负载头：种类、两个代次、帧数。
pub const FRAMES_HEAD: usize = 1 + 16 + 2;
/// 每帧头：修订号加事件数。
pub const FRAME_HEAD: usize = 8 + 4;
/// `Snapshot` 负载头：种类、四个 u64、三个 u32。
pub const SNAPSHOT_HEAD: usize = 1 + 32 + 12;
/// `Restart` 负载的编码字节数。
pub const RESTART_PAYLOAD: usize = 1;

/// 编码请求。区块不得重复，数量不得超过 [`MAX_REQUEST_CHUNKS`]。
pub fn encode_request(ticket: &[u8; 32], have_table: u32, items: &[Item]) -> Vec<u8> {
    assert!(items.len() <= MAX_REQUEST_CHUNKS);
    let mut out = REQUEST.to_vec();
    out.extend(ticket);
    out.extend(have_table.to_le_bytes());
    out.extend((items.len() as u16).to_le_bytes());
    for i in items {
        put_chunk(&mut out, i.chunk);
        out.extend(i.sub_epoch.to_le_bytes());
        out.extend(i.stream_epoch.to_le_bytes());
        out.extend(i.rev.to_le_bytes());
        out.extend(i.snapshot.to_le_bytes());
        out.extend(i.offset.to_le_bytes());
    }
    out
}

/// 线缆上的请求：标记、票据、维度作用域，然后是 [`encode_request`] 的请求体。
/// 作用域不并入请求体，所以直接对着请求体工作的服务入口与测试不受影响。
pub fn encode_scoped_request(
    ticket: &[u8; 32],
    scope: &crate::dimension::DimScope,
    have_table: u32,
    items: &[Item],
) -> Vec<u8> {
    let mut out = encode_request(ticket, have_table, items);
    let tail = out.split_off(REQUEST.len() + 32);
    scope.encode_into(&mut out);
    out.extend(tail);
    out
}

/// 回复按请求的顺序给出，坐标客户端已知道，只带三个定长核对码。
pub(super) fn echo(c: ChunkPos) -> [u8; 12] {
    let mut out = [0; 12];
    for (to, v) in out.chunks_exact_mut(4).zip([c.x, c.y, c.z]) {
        to.copy_from_slice(&hash_bits(v).to_le_bytes());
    }
    out
}

/// 位置写成离区块原点的毫米数，世界多远都是 32 位。实体总在所属区块里或紧挨着它。
fn pose(out: &mut Vec<u8>, chunk: ChunkPos, p: &PartPose) {
    let origin = [chunk.x, chunk.y, chunk.z].map(|v| v * CHUNK_MM);
    for (pos, origin) in p.pos_mm.into_iter().zip(origin) {
        let off = pos - origin;
        debug_assert_eq!(off, i64::from(off as i32), "actor far from its chunk");
        out.extend((off as i32).to_le_bytes());
    }
    for v in &p.vel_mm_s {
        out.extend(v.to_le_bytes());
    }
    out.extend(p.yaw_mdeg.to_le_bytes());
}

/// 一个事件的精确编码字节数。
pub fn event_bytes(e: &PartEvent) -> usize {
    8 + 8
        + 1
        + 8
        + match e.delta {
            D::Spawned { .. } => 4 + 28,
            D::Moved { .. } => 28,
            D::Removed { .. } => 0,
        }
}

/// 一帧的精确编码字节数（含帧头）。
pub fn frame_bytes(events: &[PartEvent]) -> usize {
    FRAME_HEAD + events.iter().map(event_bytes).sum::<usize>()
}

fn event(out: &mut Vec<u8>, e: &PartEvent) {
    out.extend(e.seq.to_le_bytes());
    out.extend(e.res.to_le_bytes());
    match e.delta {
        D::Spawned {
            id,
            kind_slot,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            out.push(TAG_SPAWN);
            out.extend(id.to_le_bytes());
            out.extend(kind_slot.to_le_bytes());
            pose(
                out,
                e.chunk,
                &PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            );
        }
        D::Moved {
            id,
            pos_mm,
            vel_mm_s,
            yaw_mdeg,
        } => {
            out.push(TAG_MOVE);
            out.extend(id.to_le_bytes());
            pose(
                out,
                e.chunk,
                &PartPose {
                    pos_mm,
                    vel_mm_s,
                    yaw_mdeg,
                },
            );
        }
        D::Removed { id } => {
            out.push(TAG_REMOVE);
            out.extend(id.to_le_bytes());
        }
    }
}

fn entity(out: &mut Vec<u8>, id: u64, t: &PartTracked) {
    out.extend(id.to_le_bytes());
    out.extend(t.res.to_le_bytes());
    out.extend(t.seq.to_le_bytes());
    out.extend(t.kind_slot.to_le_bytes());
    pose(out, t.chunk, &t.pose);
}

/// 一个区块回复的精确编码字节数。
pub fn chunk_bytes(r: &ChunkReply) -> usize {
    RECORD_MIN
        + match &r.payload {
            None => 0,
            Some(Payload::Revoked { .. }) => 8,
            Some(Payload::Current { .. }) => CURRENT_PAYLOAD,
            Some(Payload::Frames { frames, .. }) => {
                FRAMES_HEAD + frames.iter().map(|(_, e)| frame_bytes(e)).sum::<usize>()
            }
            Some(Payload::Snapshot { entities, .. }) => {
                SNAPSHOT_HEAD + entities.len() * ENTITY_BYTES
            }
            Some(Payload::Restart) => RESTART_PAYLOAD,
        }
}
