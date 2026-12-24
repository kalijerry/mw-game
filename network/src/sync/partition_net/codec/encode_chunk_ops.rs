//! 从 `codec` 拆出：`encode_chunk`、`table_bytes`、`encode_head` 等。

use super::*;

/// 编码一个区块回复。
pub fn encode_chunk(out: &mut Vec<u8>, r: &ChunkReply) {
    out.extend(echo(r.chunk));
    out.push(match r.status {
        Status::Complete => 0,
        Status::Partial => 1,
        Status::Deferred => 2,
        Status::NoAccess => 3,
    });
    let Some(p) = &r.payload else { return };
    match p {
        Payload::Revoked { through } => out.extend(through.to_le_bytes()),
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
            out.extend(
                u16::try_from(frames.len())
                    .expect("bounded frame count")
                    .to_le_bytes(),
            );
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

/// 名称表增量的编码字节数。
pub fn table_bytes(t: &TableUpdate) -> usize {
    4 + 2 + t.names.iter().map(|n| 2 + n.len()).sum::<usize>()
}

/// 编码回复头。名称表按页发送，整张表的长度随每一页下发。
pub fn encode_head(
    out: &mut Vec<u8>,
    server_seq: u64,
    table_len: u32,
    table: &TableUpdate,
    chunks: usize,
) {
    out.extend(server_seq.to_le_bytes());
    out.extend(table_len.to_le_bytes());
    out.extend(table.base_len.to_le_bytes());
    out.extend((table.names.len() as u16).to_le_bytes());
    for n in &table.names {
        out.extend((n.len() as u16).to_le_bytes());
        out.extend(n.as_bytes());
    }
    out.extend((chunks as u16).to_le_bytes());
}

/// 编码整个回复。服务端按区块增量写入，这个整体版本给测试用。
#[cfg(test)]
pub fn encode_reply(r: &Reply) -> Vec<u8> {
    let mut out = Vec::new();
    encode_head(
        &mut out,
        r.server_seq,
        r.table_len,
        &r.table,
        r.chunks.len(),
    );
    for c in &r.chunks {
        encode_chunk(&mut out, c);
    }
    out
}
