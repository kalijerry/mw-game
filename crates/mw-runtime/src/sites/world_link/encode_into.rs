//! 从 `world_link` 拆出：`encode_into`、`decode_from`、`req_id` 等。

use super::*;

pub(super) fn req_id(r: &WorldRequest) -> u32 {
    match r {
        WorldRequest::Read { id, .. } | WorldRequest::Write { id, .. } => *id,
    }
}

pub(super) fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    if b.len() < n {
        return Err("存档过短".into());
    }
    let (a, rest) = b.split_at(n);
    *b = rest;
    Ok(a)
}

pub(super) fn put_offset(out: &mut Vec<u8>, o: [i32; 3]) {
    o.iter().for_each(|v| out.extend(v.to_le_bytes()));
}

pub(super) fn get_offset(b: &mut &[u8]) -> Result<[i32; 3], String> {
    let mut o = [0i32; 3];
    for v in &mut o {
        *v = i32::from_le_bytes(take(b, 4)?.try_into().unwrap());
    }
    Ok(o)
}

pub(super) fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

pub(super) fn get_str(b: &mut &[u8]) -> Result<String, String> {
    let n = usize::from(u16::from_le_bytes(take(b, 2)?.try_into().unwrap()));
    let s = std::str::from_utf8(take(b, n)?).map_err(|_| "文本无效")?;
    if !crate::valid_id(s) {
        return Err("方块标识无效".into());
    }
    Ok(s.to_owned())
}

impl Outbox {
    /// 追加到存档字节后面。
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend(self.next.to_le_bytes());
        out.push(self.pending.len() as u8);
        for r in &self.pending {
            match r {
                WorldRequest::Read { id, offsets } => {
                    out.push(0);
                    out.extend(id.to_le_bytes());
                    out.push(offsets.len() as u8);
                    offsets.iter().for_each(|o| put_offset(out, *o));
                }
                WorldRequest::Write {
                    id,
                    offset,
                    block,
                    expect,
                } => {
                    out.push(1);
                    out.extend(id.to_le_bytes());
                    put_offset(out, *offset);
                    put_str(out, block);
                    match expect {
                        Some(e) => {
                            out.push(1);
                            put_str(out, e);
                        }
                        None => out.push(0),
                    }
                }
            }
        }
    }

    /// 从存档字节前部读出，并把 `bytes` 推进到读完之后。
    pub fn decode_from(bytes: &mut &[u8]) -> Result<Self, String> {
        let next = u32::from_le_bytes(take(bytes, 4)?.try_into().unwrap());
        let n = take(bytes, 1)?[0];
        if usize::from(n) > MAX_PENDING {
            return Err("请求数超限".into());
        }
        let mut pending = Vec::new();
        for _ in 0..n {
            let tag = take(bytes, 1)?[0];
            let id = u32::from_le_bytes(take(bytes, 4)?.try_into().unwrap());
            if id >= next || pending.iter().any(|r| req_id(r) == id) {
                return Err("请求编号无效".into());
            }
            pending.push(match tag {
                0 => {
                    let k = usize::from(take(bytes, 1)?[0]);
                    if k == 0 || k > MAX_READ {
                        return Err("读请求格数无效".into());
                    }
                    let offsets = (0..k)
                        .map(|_| get_offset(bytes))
                        .collect::<Result<_, _>>()?;
                    WorldRequest::Read { id, offsets }
                }
                1 => {
                    let offset = get_offset(bytes)?;
                    let block = get_str(bytes)?;
                    let expect = match take(bytes, 1)?[0] {
                        0 => None,
                        1 => Some(get_str(bytes)?),
                        _ => return Err("expect 标记无效".into()),
                    };
                    WorldRequest::Write {
                        id,
                        offset,
                        block,
                        expect,
                    }
                }
                _ => return Err("请求类型无效".into()),
            });
        }
        Ok(Self { next, pending })
    }
}
