//! 掉落物的存档编码：版本、个数、下一个编号，然后每个掉落物一条定长记录。
//!
//! 版本 1 只有上述内容。版本 2 在末尾追加数据表：个数 u32，然后每条（掉落物编号 u64，数据号 u32）。
//! 版本 3 再追加归属表：个数 u32，然后每条（掉落物编号 u64，附着空间编号 u32）。
//! 没有任何掉落物带数据、也没有躺在附着空间里的，仍写版本 1。

use crate::drops::ItemDrop;
use std::collections::BTreeMap;

const VERSION: u32 = 1;
const VERSION_DATA: u32 = 2;
const VERSION_SPACE: u32 = 3;
const RECORD: usize = 4 * 3 + 4 * 3 + 4 + 4 + 4 + 4 + 8;

/// 存档读不出来的原因。
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

pub(crate) fn encode(list: &[ItemDrop], next: u64, data: &BTreeMap<u64, u32>) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + list.len() * RECORD);
    let aboard: Vec<(u64, u32)> = list.iter().filter_map(|d| Some((d.id, d.space?))).collect();
    let version = if !aboard.is_empty() {
        VERSION_SPACE
    } else if !data.is_empty() {
        VERSION_DATA
    } else {
        VERSION
    };
    out.extend(version.to_le_bytes());
    out.extend((list.len() as u32).to_le_bytes());
    out.extend(next.to_le_bytes());
    for d in list {
        d.pos
            .iter()
            .chain(&d.vel)
            .for_each(|v| out.extend(v.to_le_bytes()));
        out.extend(d.item.to_le_bytes());
        out.extend(d.count.to_le_bytes());
        out.extend(d.age.to_le_bytes());
        out.extend(d.delay.to_le_bytes());
        out.extend(d.id.to_le_bytes());
    }
    if version >= VERSION_DATA {
        table(&mut out, data.iter().map(|(id, v)| (*id, *v)));
    }
    if version >= VERSION_SPACE {
        table(&mut out, aboard.into_iter());
    }
    out
}

/// 写一张从掉落物编号到数字的表。
fn table(out: &mut Vec<u8>, rows: impl ExactSizeIterator<Item = (u64, u32)>) {
    out.extend((rows.len() as u32).to_le_bytes());
    for (id, v) in rows {
        out.extend(id.to_le_bytes());
        out.extend(v.to_le_bytes());
    }
}

/// 读 `at` 处的一张表，返回内容和表后面的位置。编号须是 `list` 里的，不许重复。
fn read_table(
    bytes: &[u8],
    at: usize,
    list: &[ItemDrop],
) -> Result<(BTreeMap<u64, u32>, usize), DecodeError> {
    let short = DecodeError("掉落物附表太短");
    let take = |at: usize, n: usize| bytes.get(at..at + n);
    let head = take(at, 4).ok_or(short)?;
    let rows = u32::from_le_bytes(head.try_into().unwrap()) as usize;
    if rows > list.len() {
        return Err(DecodeError("掉落物附表条数不对"));
    }
    let mut out = BTreeMap::new();
    for i in 0..rows {
        let row = take(at + 4 + i * 12, 12).ok_or(DecodeError("掉落物附表太短"))?;
        let id = u64::from_le_bytes(row[..8].try_into().unwrap());
        let v = u32::from_le_bytes(row[8..].try_into().unwrap());
        if !list.iter().any(|d| d.id == id) || out.insert(id, v).is_some() {
            return Err(DecodeError("掉落物附表条目非法"));
        }
    }
    Ok((out, at + 4 + rows * 12))
}

type Decoded = (Vec<ItemDrop>, u64, BTreeMap<u64, u32>);

pub(crate) fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    let word = |at: usize| -> Result<[u8; 4], DecodeError> {
        bytes
            .get(at..at + 4)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))
    };
    let version = u32::from_le_bytes(word(0)?);
    if !(VERSION..=VERSION_SPACE).contains(&version) {
        return Err(DecodeError("掉落物存档版本不认识"));
    }
    let n = u32::from_le_bytes(word(4)?) as usize;
    let next = u64::from_le_bytes(
        bytes
            .get(8..16)
            .and_then(|s| s.try_into().ok())
            .ok_or(DecodeError("掉落物存档太短"))?,
    );
    let body = n
        .checked_mul(RECORD)
        .and_then(|v| v.checked_add(16))
        .ok_or(DecodeError("掉落物存档长度不对"))?;
    if bytes.len() < body || (version == VERSION && bytes.len() != body) {
        return Err(DecodeError("掉落物存档长度不对"));
    }
    let f = |at: usize| f32::from_le_bytes(word(at).unwrap_or([0; 4]));
    let u = |at: usize| u32::from_le_bytes(word(at).unwrap_or([0; 4]));
    let mut list = Vec::with_capacity(n);
    for i in 0..n {
        let b = 16 + i * RECORD;
        let id = u64::from_le_bytes(bytes[b + 40..b + 48].try_into().unwrap());
        list.push(ItemDrop {
            id,
            space: None,
            pos: [f(b), f(b + 4), f(b + 8)],
            vel: [f(b + 12), f(b + 16), f(b + 20)],
            item: u(b + 24),
            count: u(b + 28),
            age: f(b + 32),
            delay: f(b + 36),
        });
    }
    let mut data = BTreeMap::new();
    let mut end = body;
    if version >= VERSION_DATA {
        (data, end) = read_table(bytes, body, &list)?;
        if data.values().any(|&v| v == 0) || (version == VERSION_DATA && data.is_empty()) {
            return Err(DecodeError("掉落物数据表条目非法"));
        }
    }
    if version >= VERSION_SPACE {
        let aboard;
        (aboard, end) = read_table(bytes, end, &list)?;
        for d in &mut list {
            d.space = aboard.get(&d.id).copied();
        }
    }
    if end != bytes.len() {
        return Err(DecodeError("掉落物存档长度不对"));
    }
    Ok((list, next, data))
}
