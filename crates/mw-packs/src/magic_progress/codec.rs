//! `magic_progress` 的版本化二进制编解码。

use super::MagicProgress;
use mw_mod_magic::{
    MagicVictoryState, MilestoneTracker, StableRunTracker, WarpGuard, ALL_MILESTONE_EVENTS,
    SURVEY_ZONE_COUNT,
};
use mw_runtime::{BlockPos, Coord};
use std::collections::BTreeMap;

const SAVE_VERSION: u8 = 1;
const ALL_MILESTONES_MASK: u8 = (1u8 << ALL_MILESTONE_EVENTS.len()) - 1;

fn push_blob(out: &mut Vec<u8>, bytes: &[u8]) {
    let len = u32::try_from(bytes.len()).expect("魔法进度子块超过 u32");
    out.extend(len.to_le_bytes());
    out.extend(bytes);
}

fn read_bytes<'a>(cur: &mut &'a [u8], len: usize, bad: &str) -> Result<&'a [u8], String> {
    let (head, tail) = cur.split_at_checked(len).ok_or_else(|| bad.to_owned())?;
    *cur = tail;
    Ok(head)
}

fn read_u8(cur: &mut &[u8], bad: &str) -> Result<u8, String> {
    Ok(read_bytes(cur, 1, bad)?[0])
}

fn read_bool(cur: &mut &[u8], bad: &str) -> Result<bool, String> {
    match read_u8(cur, bad)? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(bad.to_owned()),
    }
}

fn read_u32(cur: &mut &[u8], bad: &str) -> Result<u32, String> {
    let raw: [u8; 4] = read_bytes(cur, 4, bad)?.try_into().unwrap();
    Ok(u32::from_le_bytes(raw))
}

fn read_u64(cur: &mut &[u8], bad: &str) -> Result<u64, String> {
    let raw: [u8; 8] = read_bytes(cur, 8, bad)?.try_into().unwrap();
    Ok(u64::from_le_bytes(raw))
}

fn read_coord(cur: &mut &[u8], bad: &str) -> Result<Coord, String> {
    let raw: [u8; 8] = read_bytes(cur, 8, bad)?.try_into().unwrap();
    Ok(Coord::from_le_bytes(raw))
}

fn read_blob<'a>(cur: &mut &'a [u8], bad: &str) -> Result<&'a [u8], String> {
    let len = usize::try_from(read_u32(cur, bad)?).map_err(|_| bad.to_owned())?;
    read_bytes(cur, len, bad)
}

pub(super) fn encode(state: &MagicProgress) -> Vec<u8> {
    let mut out = Vec::with_capacity(64 + state.warps.len() * 33);
    out.push(SAVE_VERSION);
    out.extend(state.settled_ms.to_le_bytes());
    out.push(state.milestones_mask);
    out.push(state.surveyed_zones);
    out.push(u8::from(state.crystal_infused));
    out.extend(state.recorded_high_rituals.to_le_bytes());
    out.push(u8::from(state.announced));
    push_blob(&mut out, &state.stable_run.encode());
    push_blob(&mut out, &state.victory.encode());
    let warp_count = u32::try_from(state.warps.len()).expect("失稳记录超过 u32");
    out.extend(warp_count.to_le_bytes());
    for (pos, guard) in &state.warps {
        out.extend(pos.x.to_le_bytes());
        out.extend(pos.y.to_le_bytes());
        out.extend(pos.z.to_le_bytes());
        push_blob(&mut out, &guard.encode());
    }
    out
}

pub(super) fn decode(bytes: &[u8]) -> Result<MagicProgress, String> {
    const BAD: &str = "魔法进度存档无效";
    let mut cur = bytes;
    if read_u8(&mut cur, BAD)? != SAVE_VERSION {
        return Err(BAD.to_owned());
    }
    let settled_ms = read_u64(&mut cur, BAD)?;
    let milestones_mask = read_u8(&mut cur, BAD)?;
    if milestones_mask & !ALL_MILESTONES_MASK != 0 {
        return Err(BAD.to_owned());
    }
    let surveyed_zones = read_u8(&mut cur, BAD)?;
    if usize::from(surveyed_zones) > SURVEY_ZONE_COUNT {
        return Err(BAD.to_owned());
    }
    let crystal_infused = read_bool(&mut cur, BAD)?;
    let recorded_high_rituals = read_u32(&mut cur, BAD)?;
    let announced = read_bool(&mut cur, BAD)?;
    let stable_run = StableRunTracker::decode(read_blob(&mut cur, BAD)?)?;
    let victory = MagicVictoryState::decode(read_blob(&mut cur, BAD)?)?;
    let warp_count = usize::try_from(read_u32(&mut cur, BAD)?).map_err(|_| BAD.to_owned())?;
    let mut warps = BTreeMap::new();
    for _ in 0..warp_count {
        let x = read_coord(&mut cur, BAD)?;
        let y = read_coord(&mut cur, BAD)?;
        let z = read_coord(&mut cur, BAD)?;
        let pos = BlockPos::new(x, y, z);
        if warps.contains_key(&pos) {
            return Err(BAD.to_owned());
        }
        let guard = WarpGuard::decode(read_blob(&mut cur, BAD)?)?;
        if guard.counter() > 0 {
            warps.insert(pos, guard);
        } else {
            return Err(BAD.to_owned());
        }
    }
    if !cur.is_empty() {
        return Err(BAD.to_owned());
    }
    let mut milestones = MilestoneTracker::default();
    for (idx, &event) in ALL_MILESTONE_EVENTS.iter().enumerate() {
        if (milestones_mask & (1u8 << idx)) != 0 {
            milestones.record(event);
        }
    }
    let mut state = MagicProgress {
        warps,
        milestones_mask,
        milestones,
        stable_run,
        settled_ms,
        surveyed_zones,
        crystal_infused,
        recorded_high_rituals,
        victory,
        last_report: Default::default(),
        announced,
        sync_pending: false,
    };
    state.last_report = state.local_report();
    Ok(state)
}
