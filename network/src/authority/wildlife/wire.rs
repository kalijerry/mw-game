//! MWA2 固定字段均为小端。请求和回复按同一组区块排序，各自重复坐标用于核对。
use crate::sync::{PartEvent, MAX_REPLY_BYTES};
use anyhow::{anyhow, ensure, Context, Result};
use mw_wire::{
    self as wire, ActorDeltaBatch, ActorKindTable, EnvironmentSync, Kind, WireActorDelta,
    MAX_FRAME, WIRE_VERSION,
};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::BTreeSet;

pub(crate) const REQUEST: &[u8; 4] = b"MWA2";
pub(super) const LIMIT: usize = 64;
// 6 个坐标、朝向和种类各最多 5 字节，id 最多 10，标记 1，序号与驻留号各 8。
// 给名称表、环境帧、批头、长度和校验和单独预留空间。
pub(super) const EVENT_COST: usize = 68;
pub(super) const PAGE: usize = (MAX_FRAME - 64) / EVENT_COST;
pub(super) const HEADER: usize = 64;
pub(super) const CURRENT: u8 = 0;
pub(super) const DELTA: u8 = 1;
pub(super) const SNAPSHOT: u8 = 2;
pub(super) const PARTIAL: u8 = 3;
pub(super) const DEFERRED: u8 = 4;
pub(super) const DENIED: u8 = 5;
pub(super) const RESTART: u8 = 6;

pub(super) fn chunk([x, y, z]: [i32; 3]) -> ChunkPos {
    let block = CHUNK_SIZE * 1000;
    ChunkPos::new(
        x.div_euclid(block),
        y.div_euclid(block),
        z.div_euclid(block),
    )
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(super) struct Cursor {
    pub sub: u64,
    pub epoch: u64,
    pub rev: u64,
    pub token: u64,
    pub offset: u32,
}
impl Cursor {
    fn write(self, pos: ChunkPos, out: &mut Vec<u8>) {
        for n in [pos.x, pos.y, pos.z] {
            out.extend(n.to_le_bytes())
        }
        for n in [self.sub, self.epoch, self.rev, self.token] {
            out.extend(n.to_le_bytes())
        }
        out.extend(self.offset.to_le_bytes());
    }
    fn read(bytes: &mut &[u8]) -> Result<(ChunkPos, Self)> {
        let [x, y, z] = [take(bytes)?, take(bytes)?, take(bytes)?].map(i32::from_le_bytes);
        let [sub, epoch, rev, token] =
            [take(bytes)?, take(bytes)?, take(bytes)?, take(bytes)?].map(u64::from_le_bytes);
        let offset = u32::from_le_bytes(take(bytes)?);
        Ok((
            ChunkPos::new(x, y, z),
            Self {
                sub,
                epoch,
                rev,
                token,
                offset,
            },
        ))
    }
}
fn take<const N: usize>(bytes: &mut &[u8]) -> Result<[u8; N]> {
    let (a, b) = bytes.split_at_checked(N).context("truncated MWA2")?;
    *bytes = b;
    Ok(a.try_into()?)
}
#[derive(Clone)]
pub(in crate::authority) struct Query {
    pub ticket: [u8; 32],
    pub seq: u64,
    pub(super) chunks: Vec<(ChunkPos, Cursor)>,
}
impl Query {
    pub(super) fn encode(&self) -> Vec<u8> {
        let mut out = REQUEST.to_vec();
        out.extend(self.ticket);
        out.extend(self.seq.to_le_bytes());
        out.push(self.chunks.len() as u8);
        for &(pos, c) in &self.chunks {
            c.write(pos, &mut out);
        }
        out
    }
    pub(super) fn read(mut bytes: &[u8]) -> Result<Self> {
        let ticket = take(&mut bytes)?;
        let seq = u64::from_le_bytes(take(&mut bytes)?);
        let count = take::<1>(&mut bytes)?[0] as usize;
        ensure!(seq != 0 && count <= LIMIT, "invalid MWA2 header");
        let mut seen = BTreeSet::new();
        let mut chunks = Vec::with_capacity(count);
        for _ in 0..count {
            let (pos, c) = Cursor::read(&mut bytes)?;
            ensure!(
                seen.insert(pos) && (c.offset == 0) == (c.token == 0),
                "invalid MWA2 cursor"
            );
            chunks.push((pos, c));
        }
        ensure!(bytes.is_empty(), "trailing MWA2 request");
        Ok(Self {
            ticket,
            seq,
            chunks,
        })
    }
}

fn checked<T>(r: std::result::Result<T, wire::WireError>) -> Result<T> {
    r.map_err(|e| anyhow!("bad MWA2 frame {e:?}"))
}
fn put(bytes: &mut Vec<u8>, frame: &[u8]) {
    bytes.extend((frame.len() as u32).to_le_bytes());
    bytes.extend(frame);
}
fn frame<'a>(bytes: &mut &'a [u8]) -> Result<&'a [u8]> {
    let len = u32::from_le_bytes(take(bytes)?) as usize;
    ensure!(len <= MAX_FRAME, "oversized MWA2 frame");
    let (a, b) = bytes
        .split_at_checked(len)
        .context("truncated MWA2 frame")?;
    *bytes = b;
    Ok(a)
}
pub(super) fn header(query: &Query, env: &EnvironmentSync, names: &[String]) -> Result<Vec<u8>> {
    let mut out = query.seq.to_le_bytes().to_vec();
    out.push(query.chunks.len() as u8);
    put(
        &mut out,
        &checked(wire::seal_environment(WIRE_VERSION, env))?,
    );
    let table = wire::encode_actor_table(&ActorKindTable {
        base_len: 0,
        names: names.to_vec(),
    });
    put(
        &mut out,
        &checked(wire::try_seal(WIRE_VERSION, Kind::ActorTable, &table))?,
    );
    Ok(out)
}

pub(super) struct Part {
    pub pos: ChunkPos,
    pub cursor: Cursor,
    pub status: u8,
    pub events: Vec<PartEvent>,
}
impl Part {
    pub(super) fn write(self, out: &mut Vec<u8>) -> Result<()> {
        self.cursor.write(self.pos, out);
        out.push(self.status);
        out.extend((self.events.len() as u32).to_le_bytes());
        if !self.events.is_empty() {
            let batch = ActorDeltaBatch {
                base_rev: 0,
                new_rev: self.cursor.rev,
                deltas: self.events.iter().map(|e| e.delta).collect(),
            };
            put(
                out,
                &checked(wire::try_seal(
                    WIRE_VERSION,
                    Kind::ActorDelta,
                    &wire::encode_actor_deltas(&batch),
                ))?,
            );
            for e in self.events {
                out.extend(e.seq.to_le_bytes());
                out.extend(e.res.to_le_bytes());
            }
        }
        ensure!(out.len() <= MAX_REPLY_BYTES, "MWA2 reply exhausted");
        Ok(())
    }

    fn read(bytes: &mut &[u8], name_count: u32) -> Result<Self> {
        let (pos, cursor) = Cursor::read(bytes)?;
        let status = take::<1>(bytes)?[0];
        let count = u32::from_le_bytes(take(bytes)?) as usize;
        ensure!(count <= PAGE && status <= RESTART, "invalid MWA2 part");
        ensure!(
            count == 0 || matches!(status, DELTA | SNAPSHOT | PARTIAL),
            "unexpected MWA2 events"
        );
        ensure!(
            count > 0 || !matches!(status, DELTA | PARTIAL),
            "missing MWA2 events"
        );
        let mut events = Vec::with_capacity(count);
        if count > 0 {
            let (_, kind, payload) = checked(wire::open(frame(bytes)?))?;
            ensure!(kind == Kind::ActorDelta, "expected actor updates");
            let batch = checked(wire::decode_actor_deltas(payload, name_count))?;
            ensure!(
                batch.base_rev == 0 && batch.new_rev == cursor.rev && batch.deltas.len() == count,
                "bad actor batch"
            );
            for delta in batch.deltas {
                let seq = u64::from_le_bytes(take(bytes)?);
                let res = u64::from_le_bytes(take(bytes)?);
                ensure!(seq >= res && res > 0, "invalid residency");
                if status != DELTA {
                    ensure!(
                        matches!(delta, WireActorDelta::Spawned { .. }),
                        "incomplete actor"
                    );
                }
                if let WireActorDelta::Spawned { pos_mm, .. }
                | WireActorDelta::Moved { pos_mm, .. } = delta
                {
                    ensure!(chunk(pos_mm) == pos, "actor outside chunk");
                }
                events.push(PartEvent {
                    chunk: pos,
                    seq,
                    res,
                    delta,
                });
            }
        }
        Ok(Self {
            pos,
            cursor,
            status,
            events,
        })
    }
}

pub(super) struct Reply {
    pub env: EnvironmentSync,
    pub names: Vec<String>,
    pub parts: Vec<Part>,
}
impl Reply {
    pub(super) fn decode(query: &Query, mut bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() <= MAX_REPLY_BYTES, "oversized MWA2 reply");
        let seq = u64::from_le_bytes(take(&mut bytes)?);
        let count = take::<1>(&mut bytes)?[0] as usize;
        ensure!(
            seq == query.seq && count == query.chunks.len(),
            "wrong MWA2 reply"
        );
        let (_, env) = checked(wire::open_environment(frame(&mut bytes)?))?;
        let (_, kind, payload) = checked(wire::open(frame(&mut bytes)?))?;
        ensure!(kind == Kind::ActorTable, "missing actor table");
        let table = checked(wire::decode_actor_table(payload))?;
        ensure!(
            table.base_len == 0
                && table.names.iter().collect::<BTreeSet<_>>().len() == table.names.len(),
            "invalid actor names"
        );
        let mut parts = Vec::with_capacity(count);
        for &(pos, _) in &query.chunks {
            let part = Part::read(&mut bytes, table.names.len() as u32)?;
            ensure!(part.pos == pos, "wrong MWA2 chunk");
            parts.push(part);
        }
        ensure!(bytes.is_empty(), "trailing MWA2 bytes");
        Ok(Self {
            env,
            names: table.names,
            parts,
        })
    }
}
