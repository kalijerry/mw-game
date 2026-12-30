//! 洁净室自检报告与污染源定位快照的确定性二进制编解码器。
//!
//! 所有整数字段采用小端序，世界坐标完整保留 64 位 [`mw_world::Coord`] 精度；
//! 帧尾附加确定性 64 位校验和，解码时严格校验长度上限、枚举标签、有序去重与尾部冗余。

use crate::diag_codec_io::{
    fnv1a_64, read_coords, read_count, read_pos, read_text, write_coords, write_pos, write_text,
    write_u32, write_u64, Cursor, CHECKSUM_BYTES,
};
use crate::diag_codec_tags::{
    action_from_u8, action_to_u8, phase_from_u8, phase_to_u8, pollution_kind_from_u8,
    pollution_kind_to_u8, status_from_u8, status_to_u8,
};
pub use crate::diag_codec_types::{
    CleanroomDiagSnapshot, DiagCodecError, DiagHintRecord, DiagPollutionRecord, DIAG_CODEC_MAGIC,
    DIAG_CODEC_MAX_BYTES, DIAG_CODEC_VERSION, DIAG_MAX_COORDS, DIAG_MAX_HINTS, DIAG_MAX_POLLUTION,
    DIAG_MAX_TEXT_BYTES,
};
use crate::stability::StabilitySnapshot;

const FLAG_HAS_STABILITY: u8 = 1 << 0;
const FLAG_FILTER_PRESENT: u8 = 1 << 1;
const FLAG_POWER_OK: u8 = 1 << 2;
const FLAG_KNOWN_MASK: u8 = FLAG_HAS_STABILITY | FLAG_FILTER_PRESENT | FLAG_POWER_OK;

/// 将洁净室诊断快照编码为确定性小端二进制字节流。
pub fn encode_diag_snapshot(snapshot: &CleanroomDiagSnapshot) -> Result<Vec<u8>, DiagCodecError> {
    snapshot.validate()?;

    let mut flags = 0u8;
    if snapshot.stability.is_some() {
        flags |= FLAG_HAS_STABILITY;
    }
    if snapshot.filter_present {
        flags |= FLAG_FILTER_PRESENT;
    }
    if snapshot.power_ok {
        flags |= FLAG_POWER_OK;
    }

    let mut out = Vec::with_capacity(128);
    out.extend_from_slice(&DIAG_CODEC_MAGIC);
    out.push(DIAG_CODEC_VERSION);
    out.push(flags);

    out.push(status_to_u8(snapshot.status));
    out.push(snapshot.cleanliness_pct);
    out.push(snapshot.target_cleanliness_pct);
    out.push(snapshot.projected_penalty_pct);
    out.push(snapshot.filter_life_pct);
    write_u64(&mut out, snapshot.power_available_w);
    write_u64(&mut out, snapshot.power_required_w);

    write_coords(&mut out, &snapshot.leak_coords);
    write_coords(&mut out, &snapshot.open_door_coords);
    write_coords(&mut out, &snapshot.missing_door_coords);

    write_u32(&mut out, snapshot.pollution_sources.len() as u32);
    for src in &snapshot.pollution_sources {
        write_pos(&mut out, src.pos);
        out.push(pollution_kind_to_u8(src.kind));
        out.push(src.penalty_pct);
        write_text(&mut out, &src.note);
    }

    write_u32(&mut out, snapshot.hints.len() as u32);
    for hint in &snapshot.hints {
        out.push(action_to_u8(hint.action));
        match hint.target {
            Some(pos) => {
                out.push(1);
                write_pos(&mut out, pos);
            }
            None => out.push(0),
        }
        write_text(&mut out, &hint.summary);
    }

    if let Some(stab) = snapshot.stability {
        out.push(phase_to_u8(stab.phase));
        out.push(stab.cleanliness_pct);
        write_u32(&mut out, stab.cleanliness_milli);
        write_u64(&mut out, stab.disturbance_ticks);
        match stab.countdown_ticks {
            Some(ticks) => {
                out.push(1);
                write_u64(&mut out, ticks);
            }
            None => out.push(0),
        }
        out.push(action_to_u8(stab.hint));
    }

    let sum = fnv1a_64(&out);
    write_u64(&mut out, sum);

    if out.len() > DIAG_CODEC_MAX_BYTES {
        return Err(DiagCodecError::PayloadTooLarge(out.len()));
    }
    Ok(out)
}

/// 从二进制字节流解码并完整校验洁净室诊断快照。
pub fn decode_diag_snapshot(bytes: &[u8]) -> Result<CleanroomDiagSnapshot, DiagCodecError> {
    if bytes.len() > DIAG_CODEC_MAX_BYTES {
        return Err(DiagCodecError::PayloadTooLarge(bytes.len()));
    }
    if bytes.len() < 6 + CHECKSUM_BYTES {
        return Err(DiagCodecError::Truncated);
    }

    let body_len = bytes.len() - CHECKSUM_BYTES;
    let body = &bytes[..body_len];
    let expected = u64::from_le_bytes(
        bytes[body_len..]
            .try_into()
            .map_err(|_| DiagCodecError::Truncated)?,
    );
    if fnv1a_64(body) != expected {
        return Err(DiagCodecError::ChecksumMismatch);
    }

    let mut cur = Cursor::new(body);
    let magic = cur.read_bytes(4)?;
    if magic != DIAG_CODEC_MAGIC {
        return Err(DiagCodecError::BadMagic);
    }
    let version = cur.read_u8()?;
    if version != DIAG_CODEC_VERSION {
        return Err(DiagCodecError::UnsupportedVersion(version));
    }
    let flags = cur.read_u8()?;
    if flags & !FLAG_KNOWN_MASK != 0 {
        return Err(DiagCodecError::InvalidFlags(flags));
    }

    let has_stability = flags & FLAG_HAS_STABILITY != 0;
    let filter_present = flags & FLAG_FILTER_PRESENT != 0;
    let power_ok = flags & FLAG_POWER_OK != 0;

    let status = status_from_u8(cur.read_u8()?)?;
    let cleanliness_pct = cur.read_u8()?;
    let target_cleanliness_pct = cur.read_u8()?;
    let projected_penalty_pct = cur.read_u8()?;
    let filter_life_pct = cur.read_u8()?;
    let power_available_w = cur.read_u64()?;
    let power_required_w = cur.read_u64()?;

    let leak_coords = read_coords(&mut cur, "leak_coords")?;
    let open_door_coords = read_coords(&mut cur, "open_door_coords")?;
    let missing_door_coords = read_coords(&mut cur, "missing_door_coords")?;

    let pollution_count = read_count(&mut cur, "pollution_sources", DIAG_MAX_POLLUTION)?;
    let mut pollution_sources = Vec::with_capacity(pollution_count);
    for _ in 0..pollution_count {
        let pos = read_pos(&mut cur)?;
        let kind = pollution_kind_from_u8(cur.read_u8()?)?;
        let penalty_pct = cur.read_u8()?;
        let note = read_text(&mut cur)?;
        pollution_sources.push(DiagPollutionRecord {
            pos,
            kind,
            penalty_pct,
            note,
        });
    }

    let hint_count = read_count(&mut cur, "hints", DIAG_MAX_HINTS)?;
    let mut hints = Vec::with_capacity(hint_count);
    for _ in 0..hint_count {
        let action = action_from_u8(cur.read_u8()?)?;
        let target = match cur.read_u8()? {
            0 => None,
            1 => Some(read_pos(&mut cur)?),
            value => {
                return Err(DiagCodecError::InvalidEnum {
                    field: "hint_has_target",
                    value,
                });
            }
        };
        let summary = read_text(&mut cur)?;
        hints.push(DiagHintRecord {
            action,
            target,
            summary,
        });
    }

    let stability = if has_stability {
        let phase = phase_from_u8(cur.read_u8()?)?;
        let stab_pct = cur.read_u8()?;
        let cleanliness_milli = cur.read_u32()?;
        let disturbance_ticks = cur.read_u64()?;
        let countdown_ticks = match cur.read_u8()? {
            0 => None,
            1 => Some(cur.read_u64()?),
            value => {
                return Err(DiagCodecError::InvalidEnum {
                    field: "countdown_present",
                    value,
                });
            }
        };
        let hint = action_from_u8(cur.read_u8()?)?;
        Some(StabilitySnapshot {
            phase,
            cleanliness_pct: stab_pct,
            cleanliness_milli,
            disturbance_ticks,
            countdown_ticks,
            hint,
        })
    } else {
        None
    };

    if cur.remaining() != 0 {
        return Err(DiagCodecError::TrailingBytes(cur.remaining()));
    }

    let snapshot = CleanroomDiagSnapshot {
        status,
        cleanliness_pct,
        target_cleanliness_pct,
        projected_penalty_pct,
        leak_coords,
        open_door_coords,
        missing_door_coords,
        filter_present,
        filter_life_pct,
        power_ok,
        power_available_w,
        power_required_w,
        pollution_sources,
        hints,
        stability,
    };
    snapshot.validate()?;
    Ok(snapshot)
}
