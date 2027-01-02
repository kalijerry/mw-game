//! 两种缓存独立编解码。先核对长度和校验和，再验证坐标、列序和总量。
use super::{region, valid, ChunkPos, Column, Index, Marks, Records, LIMIT};
use mw_save::{Reader, Writer};

fn position(reader: &mut Reader<'_>) -> Option<ChunkPos> {
    let [x, y, z] = reader.coords().ok()?;
    let p = ChunkPos { x, y, z };
    valid(p).then_some(p)
}

pub(super) fn encode_marks(marks: &Marks) -> Vec<u8> {
    let mut writer = Writer::new();
    for p in marks.iter().rev().take(LIMIT) {
        writer.coords([p.x, p.y, p.z]);
    }
    writer.finish()
}

pub(super) fn marks(bytes: &[u8]) -> Option<Marks> {
    let mut reader = Reader::new(bytes);
    let mut out = Marks::new();
    while !reader.is_empty() {
        if out.len() == LIMIT || !out.insert(position(&mut reader)?) {
            return None;
        }
    }
    Some(out)
}

pub(super) fn encode_index(index: &Index) -> Vec<u8> {
    let mut writer = Writer::new();
    for (&r, (stamp, data)) in index {
        writer.coords(r).u64(*stamp).u16(data.len() as u16);
        for (p, columns) in data {
            writer.coords([p.x, p.y, p.z]).u16(columns.len() as u16);
            for column in columns {
                let [red, green, blue] = column.color;
                writer.u8(column.at).u8(column.y).u8(red).u8(green).u8(blue);
            }
        }
    }
    writer.finish()
}

pub(super) fn index(bytes: &[u8]) -> Option<Index> {
    let mut reader = Reader::new(bytes);
    let mut out = Index::new();
    let mut remaining = LIMIT;
    while !reader.is_empty() {
        let r = reader.coords().ok()?;
        let stamp = reader.u64().ok()?;
        let count = usize::from(reader.u16().ok()?);
        if count > 512 || count > remaining || out.len() == LIMIT || out.contains_key(&r) {
            return None;
        }
        remaining -= count;
        let mut records = Records::new();
        for _ in 0..count {
            let p = position(&mut reader)?;
            let n = usize::from(reader.u16().ok()?);
            if region(p) != r || !(1..=256).contains(&n) || records.contains_key(&p) {
                return None;
            }
            let mut columns = Vec::with_capacity(n);
            for _ in 0..n {
                let at = reader.u8().ok()?;
                let y = reader.u8().ok()?;
                if y >= 16 || columns.last().is_some_and(|c: &Column| c.at >= at) {
                    return None;
                }
                let color = [reader.u8().ok()?, reader.u8().ok()?, reader.u8().ok()?];
                columns.push(Column { at, y, color });
            }
            records.insert(p, columns);
        }
        out.insert(r, (stamp, records));
    }
    Some(out)
}
