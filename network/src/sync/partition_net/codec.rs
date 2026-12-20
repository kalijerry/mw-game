//! `MWA2` 编码。小端；回复总大小由服务端按预算控制，这里只负责格式。

use super::msg::*;
use crate::sync::{PartEvent, PartPose, PartTracked};
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

pub(super) const TAG_SPAWN: u8 = 0;
pub(super) const TAG_MOVE: u8 = 1;
pub(super) const TAG_REMOVE: u8 = 2;

/// 编码请求。区块不得重复，数量不得超过 [`MAX_REQUEST_CHUNKS`]。
pub fn encode_request(ticket: &[u8; 32], items: &[Item]) -> Vec<u8> {
    assert!(items.len() <= MAX_REQUEST_CHUNKS);
    let mut out = REQUEST.to_vec();
    out.extend(ticket);
    out.extend((items.len() as u16).to_le_bytes());
    for i in items {
        chunk(&mut out, i.chunk);
        out.extend(i.sub_epoch.to_le_bytes());
        out.extend(i.stream_epoch.to_le_bytes());
        out.extend(i.rev.to_le_bytes());
        out.extend(i.snapshot.to_le_bytes());
        out.extend(i.offset.to_le_bytes());
    }
    out
}

fn chunk(out: &mut Vec<u8>, c: ChunkPos) {
    for v in [c.x, c.y, c.z] {
        out.extend(v.to_le_bytes());
    }
}

fn pose(out: &mut Vec<u8>, p: &PartPose) {
    for v in p.pos_mm.iter().chain(&p.vel_mm_s) {
        out.extend(v.to_le_bytes());
    }
    out.extend(p.yaw_mdeg.to_le_bytes());
}

/// 一个事件的编码字节数上限（出生记录最大）。
pub const MAX_EVENT_BYTES: usize = 8 + 8 + 1 + 8 + 4 + 28;
/// 一个快照实体的编码字节数。
pub const ENTITY_BYTES: usize = 8 + 8 + 8 + 4 + 28;

pub(super) fn event(out: &mut Vec<u8>, e: &PartEvent) {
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
    pose(out, &t.pose);
}

/// 编码一个区块回复。
pub fn encode_chunk(out: &mut Vec<u8>, r: &ChunkReply) {
    chunk(out, r.chunk);
    out.push(match r.status {
        Status::Complete => 0,
        Status::Partial => 1,
        Status::Deferred => 2,
        Status::NoAccess => 3,
    });
    let Some(p) = &r.payload else { return };
    match p {
        Payload::Current {
            sub_epoch,
            stream_epoch,
            rev,
        } => {
            out.push(0);
            for v in [sub_epoch, stream_epoch, rev] {
                out.extend(v.to_le_bytes());
            }
        }
        Payload::Frames {
            sub_epoch,
            stream_epoch,
            frames,
        } => {
            out.push(1);
            out.extend(sub_epoch.to_le_bytes());
            out.extend(stream_epoch.to_le_bytes());
            out.extend((frames.len() as u16).to_le_bytes());
            for (rev, events) in frames {
                out.extend(rev.to_le_bytes());
                out.extend((events.len() as u32).to_le_bytes());
                for e in events {
                    event(out, e);
                }
            }
        }
        Payload::Snapshot {
            sub_epoch,
            stream_epoch,
            rev,
            snapshot,
            offset,
            next,
            entities,
        } => {
            out.push(2);
            for v in [sub_epoch, stream_epoch, rev, snapshot] {
                out.extend(v.to_le_bytes());
            }
            out.extend(offset.to_le_bytes());
            out.extend(next.to_le_bytes());
            out.extend((entities.len() as u32).to_le_bytes());
            for (id, t) in entities {
                entity(out, *id, t);
            }
        }
        Payload::Restart => out.push(3),
    }
}

/// 编码整个回复：区块数加各区块记录。服务端按区块增量写入，这个整体版本只给测试用。
#[cfg(test)]
pub fn encode_reply(chunks: &[ChunkReply]) -> Vec<u8> {
    let mut out = (chunks.len() as u16).to_le_bytes().to_vec();
    for c in chunks {
        encode_chunk(&mut out, c);
    }
    out
}
