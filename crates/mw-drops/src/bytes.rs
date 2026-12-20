//! 掉落物的存档编码：版本、个数、下一个编号，然后每个掉落物一条定长记录。
//! 第 2 版在每条定长记录后追加稳定物品键与完整附加数据。

use crate::drops::ItemDrop;

const RECORD: usize = 4 * 3 + 4 * 3 + 4 + 4 + 4 + 4 + 8;
const MAX_KEY: usize = 256;
const MAX_ENTRIES: usize = 64;
const MAX_VALUE: usize = 4096;

/// 存档读不出来的原因。
#[derive(Debug, PartialEq, Eq)]
pub struct DecodeError(pub &'static str);

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

fn put_str(out: &mut Vec<u8>, s: &[u8]) {
    out.extend((s.len() as u32).to_le_bytes());
    out.extend(s);
}

pub(crate) fn encode(list: &[ItemDrop], next: u64, version: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(16 + list.len() * RECORD);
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
        if version >= 2 {
            put_str(&mut out, d.key.as_bytes());
            out.extend((d.data.len() as u32).to_le_bytes());
            for (k, v) in &d.data {
                put_str(&mut out, k.as_bytes());
                put_str(&mut out, v);
            }
        }
    }
    out
}

struct Cursor<'a>(&'a [u8]);

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.0.len() < n {
            return Err(DecodeError("掉落物存档太短"));
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn f32(&mut self) -> Result<f32, DecodeError> {
        Ok(f32::from_bits(self.u32()?))
    }
    fn blob(&mut self, max: usize) -> Result<&'a [u8], DecodeError> {
        let n = self.u32()? as usize;
        if n > max {
            return Err(DecodeError("掉落物存档字段过长"));
        }
        self.take(n)
    }
    fn text(&mut self, max: usize) -> Result<String, DecodeError> {
        String::from_utf8(self.blob(max)?.to_vec()).map_err(|_| DecodeError("掉落物存档键非 UTF-8"))
    }
}

pub(crate) fn decode(bytes: &[u8]) -> Result<(Vec<ItemDrop>, u64), DecodeError> {
    let mut c = Cursor(bytes);
    let version = c.u32()?;
    if !(1..=2).contains(&version) {
        return Err(DecodeError("掉落物存档版本不认识"));
    }
    let n = c.u32()? as usize;
    let next = u64::from_le_bytes(c.take(8)?.try_into().unwrap());
    if n > c.0.len() / RECORD {
        return Err(DecodeError("掉落物存档长度不对"));
    }
    let mut list = Vec::with_capacity(n);
    for _ in 0..n {
        let pos = [c.f32()?, c.f32()?, c.f32()?];
        let vel = [c.f32()?, c.f32()?, c.f32()?];
        let (item, count) = (c.u32()?, c.u32()?);
        let (age, delay) = (c.f32()?, c.f32()?);
        let id = u64::from_le_bytes(c.take(8)?.try_into().unwrap());
        let (mut key, mut data) = (String::new(), Vec::new());
        if version >= 2 {
            key = c.text(MAX_KEY)?;
            let entries = c.u32()? as usize;
            if entries > MAX_ENTRIES {
                return Err(DecodeError("掉落物存档附加数据过多"));
            }
            for _ in 0..entries {
                let k = c.text(MAX_KEY)?;
                data.push((k, c.blob(MAX_VALUE)?.to_vec()));
            }
            if data.windows(2).any(|w| w[0].0 >= w[1].0) {
                return Err(DecodeError("掉落物存档附加数据未按键升序"));
            }
        }
        list.push(ItemDrop {
            id,
            pos,
            vel,
            item,
            key,
            data,
            count,
            age,
            delay,
        });
    }
    if !c.0.is_empty() {
        return Err(DecodeError("掉落物存档长度不对"));
    }
    Ok((list, next))
}
