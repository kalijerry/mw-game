//! `authority-jukebox` 存档域字节编码与解码（64 位 `Coord`）。

use super::{
    JukeboxState, FLAG_FINISHED, FLAG_MANUAL_STOP, FLAG_MASK, FLAG_PLAYING, FLAG_PLAYLIST,
    JUKEBOX_VERSION,
};
use crate::wire::Reader;
use mw_runtime::{put3, Coord};
use std::collections::BTreeMap;

/// 将修订号与全部唱片机状态编码为 `authority-jukebox` 域字节（按坐标升序）。
pub fn encode_records(rev: u64, records: &BTreeMap<[Coord; 3], JukeboxState>) -> Vec<u8> {
    let mut out = Vec::with_capacity(13 + records.len() * 64);
    out.push(JUKEBOX_VERSION);
    out.extend(rev.to_le_bytes());
    out.extend((records.len() as u32).to_le_bytes());
    for (pos, st) in records {
        put3(&mut out, *pos);
        out.push(st.track);
        out.push(st.next_track);
        out.push(st.flags());
        out.extend(st.start_ms.to_le_bytes());
        out.extend(st.source_slot.to_le_bytes());
        put3(&mut out, st.chest_pos);
    }
    out
}

/// 解码 `authority-jukebox` 域字节，拒绝坏版本、越界编号、未知标志位、重复坐标、截断与多余字节。
pub fn decode_records(bytes: &[u8]) -> Result<(u64, BTreeMap<[Coord; 3], JukeboxState>), String> {
    let mut r = Reader(bytes);
    let ver = r.take(1)?[0];
    if ver != JUKEBOX_VERSION {
        return Err(format!("不支持的唱片机存档版本 {ver}"));
    }
    let rev = r.time()?;
    let count = r.word()? as usize;
    if count > r.0.len() / 19 {
        return Err("唱片机记录计数超出数据长度".into());
    }
    let mut out = BTreeMap::new();
    for _ in 0..count {
        let pos = r.pos()?;
        if out.contains_key(&pos) {
            return Err(format!("唱片机坐标重复 {pos:?}"));
        }
        let head = r.take(3)?;
        let (track, next_track, flags) = (head[0], head[1], head[2]);
        if track > 15 || next_track > 15 || flags & !FLAG_MASK != 0 {
            return Err("唱片机字段取值越界".into());
        }
        let start_ms = r.time()?;
        let source_slot = u16::from_le_bytes(r.take(2)?.try_into().unwrap());
        let chest_pos = r.pos()?;
        out.insert(
            pos,
            JukeboxState {
                track,
                next_track,
                playing: flags & FLAG_PLAYING != 0,
                finished: flags & FLAG_FINISHED != 0,
                playlist: flags & FLAG_PLAYLIST != 0,
                manual_stop: flags & FLAG_MANUAL_STOP != 0,
                start_ms,
                source_slot,
                chest_pos,
            },
        );
    }
    r.finish()?;
    Ok((rev, out))
}
