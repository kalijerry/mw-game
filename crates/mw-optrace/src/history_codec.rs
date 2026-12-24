//! [`InspectSnapshot`] 与 [`HistoryTarget`] 的带界二进制编解码。

use crate::history::{
    ChangeCause, ChangeRecord, DropInspect, HistoryTarget, InspectSnapshot, MobInspect,
};
use crate::DecodeError;

mod wire;
use wire::{write_opt_str, write_opt_u32, write_str, Reader};

/// 文件/载荷魔数。
const MAGIC: &[u8; 4] = b"MWI0";
/// 当前编解码版本。
pub const VERSION: u8 = 1;
/// 单条改动说明字节上限。
pub const MAX_DETAIL_BYTES: usize = 128;
/// 单份快照最多携带的改动条数。
pub const MAX_HISTORY_PER_SNAPSHOT: usize = 128;
/// 单份快照最多携带的通用状态行数。
pub const MAX_STATE_LINES: usize = 64;
/// 生物附加字段数量上限。
pub const MAX_EXTRA_FIELDS: usize = 32;

const MAX_STR_BYTES: usize = 256;

/// 把检查目标编码成定长短字节。
pub fn encode_target(target: HistoryTarget, out: &mut Vec<u8>) {
    match target {
        HistoryTarget::Block(pos) => {
            out.push(0);
            for v in pos {
                out.extend_from_slice(&v.to_le_bytes());
            }
        }
        HistoryTarget::Entity(id) => {
            out.push(1);
            out.extend_from_slice(&id.to_le_bytes());
        }
        HistoryTarget::Drop(id) => {
            out.push(2);
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
}

/// 从字节流解码检查目标。
pub fn decode_target(bytes: &[u8]) -> Result<(HistoryTarget, &[u8]), DecodeError> {
    let mut r = Reader(bytes);
    let target = read_target(&mut r)?;
    Ok((target, r.rest()))
}

/// 编码整份 [`InspectSnapshot`]。
pub fn encode_snapshot(snap: &InspectSnapshot) -> Vec<u8> {
    let mut out = Vec::with_capacity(256);
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    encode_target(snap.target, &mut out);
    out.extend_from_slice(&snap.game_ms.to_le_bytes());

    let state_len = snap.state_lines.len().min(MAX_STATE_LINES);
    out.extend_from_slice(&(state_len as u16).to_le_bytes());
    for (k, v) in snap.state_lines.iter().take(state_len) {
        write_str(&mut out, k, MAX_STR_BYTES);
        write_str(&mut out, v, MAX_STR_BYTES);
    }
    encode_mob(snap.mob.as_ref(), &mut out);
    encode_drop(snap.drop.as_ref(), &mut out);

    let hist_len = snap.history.len().min(MAX_HISTORY_PER_SNAPSHOT);
    out.extend_from_slice(&(hist_len as u16).to_le_bytes());
    for rec in snap.history.iter().take(hist_len) {
        out.extend_from_slice(&rec.seq.to_le_bytes());
        out.extend_from_slice(&rec.game_ms.to_le_bytes());
        encode_target(rec.target, &mut out);
        encode_cause(&rec.cause, &mut out);
        write_str(&mut out, &rec.detail, MAX_DETAIL_BYTES);
    }
    out
}

/// 解码 [`InspectSnapshot`]，长度与版本异常均返回错误，不崩溃。
pub fn decode_snapshot(bytes: &[u8]) -> Result<InspectSnapshot, DecodeError> {
    let mut r = Reader(bytes);
    if r.take(4)? != MAGIC {
        return Err(DecodeError::Magic);
    }
    let ver = r.u8()?;
    if ver != VERSION {
        return Err(DecodeError::Version(u16::from(ver)));
    }
    let target = read_target(&mut r)?;
    let game_ms = r.u64()?;
    let state_len = usize::from(r.u16()?);
    if state_len > MAX_STATE_LINES {
        return Err(DecodeError::Truncated);
    }
    let mut state_lines = Vec::with_capacity(state_len);
    for _ in 0..state_len {
        state_lines.push((r.str(MAX_STR_BYTES)?, r.str(MAX_STR_BYTES)?));
    }
    let mob = match r.u8()? {
        0 => None,
        1 => Some(read_mob(&mut r)?),
        _ => return Err(DecodeError::Truncated),
    };
    let drop = match r.u8()? {
        0 => None,
        1 => Some(read_drop(&mut r)?),
        _ => return Err(DecodeError::Truncated),
    };
    let hist_len = usize::from(r.u16()?);
    if hist_len > MAX_HISTORY_PER_SNAPSHOT {
        return Err(DecodeError::Truncated);
    }
    let mut history = Vec::with_capacity(hist_len);
    for _ in 0..hist_len {
        history.push(ChangeRecord {
            seq: r.u64()?,
            game_ms: r.u64()?,
            target: read_target(&mut r)?,
            cause: read_cause(&mut r)?,
            detail: r.str(MAX_DETAIL_BYTES)?,
        });
    }
    if !r.rest().is_empty() {
        return Err(DecodeError::Truncated);
    }
    Ok(InspectSnapshot {
        target,
        game_ms,
        state_lines,
        mob,
        drop,
        history,
    })
}

fn encode_mob(mob: Option<&MobInspect>, out: &mut Vec<u8>) {
    let Some(m) = mob else {
        out.push(0);
        return;
    };
    out.push(1);
    out.extend_from_slice(&m.id.to_le_bytes());
    write_str(out, &m.kind, MAX_STR_BYTES);
    for v in m.pos_mm {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in m.vel_mm_s {
        out.extend_from_slice(&v.to_le_bytes());
    }
    write_opt_u32(out, m.hp);
    write_opt_u32(out, m.max_hp);
    write_opt_u32(out, m.cooldown_left_ms);
    write_opt_str(out, m.target.as_deref(), MAX_STR_BYTES);
    out.push(u8::from(m.down));
    out.extend_from_slice(&m.hurt_seq.to_le_bytes());
    let extra_len = m.extra.len().min(MAX_EXTRA_FIELDS);
    out.extend_from_slice(&(extra_len as u16).to_le_bytes());
    for (k, v) in m.extra.iter().take(extra_len) {
        write_str(out, k, MAX_STR_BYTES);
        write_str(out, v, MAX_STR_BYTES);
    }
}

fn encode_drop(drop: Option<&DropInspect>, out: &mut Vec<u8>) {
    let Some(d) = drop else {
        out.push(0);
        return;
    };
    out.push(1);
    out.extend_from_slice(&d.id.to_le_bytes());
    out.extend_from_slice(&d.item.to_le_bytes());
    write_str(out, &d.item_name, MAX_STR_BYTES);
    out.extend_from_slice(&d.count.to_le_bytes());
    for v in d.pos_mm {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&d.age_ms.to_le_bytes());
    out.extend_from_slice(&d.pickup_delay_ms.to_le_bytes());
}

fn encode_cause(cause: &ChangeCause, out: &mut Vec<u8>) {
    match cause {
        ChangeCause::Player { player, op } => {
            out.push(0);
            out.extend_from_slice(&player.to_le_bytes());
            out.extend_from_slice(&op.to_le_bytes());
        }
        ChangeCause::Machine { pos, kind } => {
            out.push(1);
            for v in pos {
                out.extend_from_slice(&v.to_le_bytes());
            }
            write_str(out, kind, 64);
        }
        ChangeCause::Blast { owner } => {
            out.push(2);
            out.extend_from_slice(&owner.to_le_bytes());
        }
        ChangeCause::Fluid => out.push(3),
        ChangeCause::Physics => out.push(4),
        ChangeCause::System { tag } => {
            out.push(5);
            out.extend_from_slice(&tag.to_le_bytes());
        }
    }
}

fn read_cause(r: &mut Reader<'_>) -> Result<ChangeCause, DecodeError> {
    match r.u8()? {
        0 => Ok(ChangeCause::Player {
            player: r.u64()?,
            op: r.u64()?,
        }),
        1 => Ok(ChangeCause::Machine {
            pos: [r.i64()?, r.i64()?, r.i64()?],
            kind: r.str(64)?,
        }),
        2 => Ok(ChangeCause::Blast { owner: r.u64()? }),
        3 => Ok(ChangeCause::Fluid),
        4 => Ok(ChangeCause::Physics),
        5 => Ok(ChangeCause::System { tag: r.u16()? }),
        _ => Err(DecodeError::Truncated),
    }
}

fn read_target(r: &mut Reader<'_>) -> Result<HistoryTarget, DecodeError> {
    match r.u8()? {
        0 => Ok(HistoryTarget::Block([r.i64()?, r.i64()?, r.i64()?])),
        1 => Ok(HistoryTarget::Entity(r.u64()?)),
        2 => Ok(HistoryTarget::Drop(r.u64()?)),
        _ => Err(DecodeError::Truncated),
    }
}

fn read_mob(r: &mut Reader<'_>) -> Result<MobInspect, DecodeError> {
    let id = r.u64()?;
    let kind = r.str(MAX_STR_BYTES)?;
    let pos_mm = [r.i64()?, r.i64()?, r.i64()?];
    let vel_mm_s = [r.i32()?, r.i32()?, r.i32()?];
    let hp = r.opt_u32()?;
    let max_hp = r.opt_u32()?;
    let cooldown_left_ms = r.opt_u32()?;
    let target = r.opt_str(MAX_STR_BYTES)?;
    let down = match r.u8()? {
        0 => false,
        1 => true,
        _ => return Err(DecodeError::Truncated),
    };
    let hurt_seq = r.u16()?;
    let extra_len = usize::from(r.u16()?);
    if extra_len > MAX_EXTRA_FIELDS {
        return Err(DecodeError::Truncated);
    }
    let mut extra = Vec::with_capacity(extra_len);
    for _ in 0..extra_len {
        extra.push((r.str(MAX_STR_BYTES)?, r.str(MAX_STR_BYTES)?));
    }
    Ok(MobInspect {
        id,
        kind,
        pos_mm,
        vel_mm_s,
        hp,
        max_hp,
        cooldown_left_ms,
        target,
        down,
        hurt_seq,
        extra,
    })
}

fn read_drop(r: &mut Reader<'_>) -> Result<DropInspect, DecodeError> {
    Ok(DropInspect {
        id: r.u64()?,
        item: r.u32()?,
        item_name: r.str(MAX_STR_BYTES)?,
        count: r.u32()?,
        pos_mm: [r.i64()?, r.i64()?, r.i64()?],
        age_ms: r.u64()?,
        pickup_delay_ms: r.u64()?,
    })
}
