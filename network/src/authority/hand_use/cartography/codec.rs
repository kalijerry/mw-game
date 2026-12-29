//! 权威制图域状态二进制编解码：修订号、编号地图仓库、展示框墙面与玩家最近死亡坐标。

use mw_coord::Coord;
use mw_map::{MapSheetStore, WallFrameStore};
use std::collections::BTreeMap;

const MAGIC: [u8; 4] = *b"MWAC";
const VERSION: u8 = 1;

pub(super) struct Snapshot {
    pub(super) rev: u64,
    pub(super) sheets: MapSheetStore,
    pub(super) walls: WallFrameStore,
    pub(super) last_deaths: BTreeMap<u64, (String, [Coord; 3])>,
}

pub(super) fn encode(
    rev: u64,
    sheets: &MapSheetStore,
    walls: &WallFrameStore,
    last_deaths: &BTreeMap<u64, (String, [Coord; 3])>,
) -> Vec<u8> {
    let sb = sheets.encode();
    let wb = walls.encode();
    let mut out = Vec::with_capacity(24 + sb.len() + wb.len() + last_deaths.len() * 48);
    out.extend_from_slice(&MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&rev.to_le_bytes());
    out.extend_from_slice(&(sb.len() as u32).to_le_bytes());
    out.extend_from_slice(&sb);
    out.extend_from_slice(&(wb.len() as u32).to_le_bytes());
    out.extend_from_slice(&wb);
    out.extend_from_slice(&(last_deaths.len() as u32).to_le_bytes());
    for (&player, (dim, pos)) in last_deaths {
        out.extend_from_slice(&player.to_le_bytes());
        let d = dim.as_bytes();
        out.extend_from_slice(&(d.len() as u16).to_le_bytes());
        out.extend_from_slice(d);
        for axis in *pos {
            out.extend_from_slice(&axis.to_le_bytes());
        }
    }
    out
}

pub(super) fn decode(bytes: &[u8]) -> Option<Snapshot> {
    if bytes.len() < 17 || bytes[..4] != MAGIC || bytes[4] != VERSION {
        return None;
    }
    let mut pos = 5usize;
    let take = |pos: &mut usize, n: usize| -> Option<&[u8]> {
        let end = pos.checked_add(n)?;
        let s = bytes.get(*pos..end)?;
        *pos = end;
        Some(s)
    };
    let rev = u64::from_le_bytes(take(&mut pos, 8)?.try_into().ok()?);
    let slen = u32::from_le_bytes(take(&mut pos, 4)?.try_into().ok()?) as usize;
    let sheets = MapSheetStore::decode(take(&mut pos, slen)?)?;
    let wlen = u32::from_le_bytes(take(&mut pos, 4)?.try_into().ok()?) as usize;
    let walls = WallFrameStore::decode(take(&mut pos, wlen)?)?;
    let dcount = u32::from_le_bytes(take(&mut pos, 4)?.try_into().ok()?) as usize;
    let mut last_deaths = BTreeMap::new();
    for _ in 0..dcount {
        let player = u64::from_le_bytes(take(&mut pos, 8)?.try_into().ok()?);
        let dlen = u16::from_le_bytes(take(&mut pos, 2)?.try_into().ok()?) as usize;
        let dim = std::str::from_utf8(take(&mut pos, dlen)?).ok()?.to_owned();
        let x = i64::from_le_bytes(take(&mut pos, 8)?.try_into().ok()?);
        let y = i64::from_le_bytes(take(&mut pos, 8)?.try_into().ok()?);
        let z = i64::from_le_bytes(take(&mut pos, 8)?.try_into().ok()?);
        last_deaths.insert(player, (dim, [x, y, z]));
    }
    if pos != bytes.len() {
        return None;
    }
    Some(Snapshot {
        rev,
        sheets,
        walls,
        last_deaths,
    })
}
