//! 深暗盲守首领状态的紧凑二进制编解码与校验。
//!
//! 固定使用小端序与 64 位 [`Coord`]；`BTreeMap` 按键严格升序编码，解码拒绝重复或乱序键、
//! 超限条目数、非法阶段/健康不变量及尾随字节。

use std::collections::BTreeMap;

use mw_coord::Coord;

use crate::boss_beacon_codec::{CodecReader, CodecWriter, MAX_CODEC_MAP_ENTRIES, TAG_DEEP_WARDEN};
use crate::deep_warden::{
    DeepWardenPhase, DeepWardenState, WarningTracker, DEEP_WARDEN_MAX_ANGER,
    DEEP_WARDEN_MAX_WARNING_LEVEL,
};

fn encode_phase(w: &mut CodecWriter, phase: DeepWardenPhase) {
    match phase {
        DeepWardenPhase::Dormant => w.put_u8(0),
        DeepWardenPhase::Emerging { remaining_ticks } => {
            w.put_u8(1);
            w.put_u32(remaining_ticks);
        }
        DeepWardenPhase::Investigating {
            target_pos,
            idle_remaining_ticks,
        } => {
            w.put_u8(2);
            w.put_coord3(target_pos);
            w.put_u32(idle_remaining_ticks);
        }
        DeepWardenPhase::Chasing { target_id } => {
            w.put_u8(3);
            w.put_u64(target_id);
        }
        DeepWardenPhase::SonicCharging {
            target_id,
            charge_remaining_ticks,
        } => {
            w.put_u8(4);
            w.put_u64(target_id);
            w.put_u32(charge_remaining_ticks);
        }
        DeepWardenPhase::Burrowing { remaining_ticks } => {
            w.put_u8(5);
            w.put_u32(remaining_ticks);
        }
        DeepWardenPhase::Defeated => w.put_u8(6),
    }
}

fn decode_phase(r: &mut CodecReader<'_>) -> Result<DeepWardenPhase, String> {
    match r.u8()? {
        0 => Ok(DeepWardenPhase::Dormant),
        1 => Ok(DeepWardenPhase::Emerging {
            remaining_ticks: r.u32()?,
        }),
        2 => Ok(DeepWardenPhase::Investigating {
            target_pos: r.coord3()?,
            idle_remaining_ticks: r.u32()?,
        }),
        3 => Ok(DeepWardenPhase::Chasing {
            target_id: r.u64()?,
        }),
        4 => Ok(DeepWardenPhase::SonicCharging {
            target_id: r.u64()?,
            charge_remaining_ticks: r.u32()?,
        }),
        5 => Ok(DeepWardenPhase::Burrowing {
            remaining_ticks: r.u32()?,
        }),
        6 => Ok(DeepWardenPhase::Defeated),
        other => Err(format!("invalid deep warden phase tag: {other}")),
    }
}

fn encode_warning(w: &mut CodecWriter, warning: &WarningTracker) {
    w.put_u8(warning.level);
    w.put_u64(warning.decay_remaining_ticks);
    w.put_u64(warning.decay_interval_ticks);
}

fn decode_warning(r: &mut CodecReader<'_>) -> Result<WarningTracker, String> {
    let level = r.u8()?;
    let decay_remaining_ticks = r.u64()?;
    let decay_interval_ticks = r.u64()?;
    if level > DEEP_WARDEN_MAX_WARNING_LEVEL {
        return Err(format!("invalid warning level: {level}"));
    }
    if decay_interval_ticks == 0 {
        return Err("warning decay interval must be non-zero".into());
    }
    if level == 0 && decay_remaining_ticks != 0 {
        return Err("zero warning level must have zero remaining decay ticks".into());
    }
    Ok(WarningTracker {
        level,
        decay_remaining_ticks,
        decay_interval_ticks,
    })
}

fn read_map_len(r: &mut CodecReader<'_>, label: &str) -> Result<usize, String> {
    let len = r.u32()? as usize;
    if len > MAX_CODEC_MAP_ENTRIES {
        return Err(format!("{label} exceeds max entries: {len}"));
    }
    Ok(len)
}

/// 将 [`DeepWardenState`] 编码为紧凑二进制字节流。
pub fn encode_deep_warden_state(state: &DeepWardenState) -> Vec<u8> {
    let mut w = CodecWriter::with_header(TAG_DEEP_WARDEN);
    w.put_coord3(state.pos);
    w.put_u32(state.health);
    w.put_u32(state.max_health);
    encode_phase(&mut w, state.phase);
    encode_warning(&mut w, &state.warning);
    w.put_u32(state.anger_by_target.len() as u32);
    for (&id, &anger) in &state.anger_by_target {
        w.put_u64(id);
        w.put_u16(anger);
    }
    w.put_u64(state.anger_decay_accum_ticks);
    w.put_u32(state.sonic_cooldown_ticks);
    w.put_u64(state.elapsed_ticks);
    w.put_u32(state.last_known_positions.len() as u32);
    for (&id, &pos) in &state.last_known_positions {
        w.put_u64(id);
        w.put_coord3(pos);
    }
    w.finish()
}

/// 解码并校验 [`DeepWardenState`] 字节流。
pub fn decode_deep_warden_state(bytes: &[u8]) -> Result<DeepWardenState, String> {
    let mut r = CodecReader::new(bytes, TAG_DEEP_WARDEN)?;
    let pos = r.coord3()?;
    let health = r.u32()?;
    let max_health = r.u32()?;
    if max_health == 0 || health > max_health {
        return Err("invalid deep warden health bounds".into());
    }
    let phase = decode_phase(&mut r)?;
    if matches!(phase, DeepWardenPhase::Defeated) != (health == 0) {
        return Err("deep warden defeated phase must match zero health".into());
    }
    let warning = decode_warning(&mut r)?;

    let anger_len = read_map_len(&mut r, "anger_by_target")?;
    let mut anger_by_target = BTreeMap::new();
    let mut prev_anger_key: Option<u64> = None;
    for _ in 0..anger_len {
        let id = r.u64()?;
        let anger = r.u16()?;
        if prev_anger_key.is_some_and(|prev| id <= prev) {
            return Err("anger_by_target keys must be strictly ascending".into());
        }
        if anger > DEEP_WARDEN_MAX_ANGER {
            return Err(format!("anger value exceeds max: {anger}"));
        }
        prev_anger_key = Some(id);
        anger_by_target.insert(id, anger);
    }

    let anger_decay_accum_ticks = r.u64()?;
    let sonic_cooldown_ticks = r.u32()?;
    let elapsed_ticks = r.u64()?;

    let pos_len = read_map_len(&mut r, "last_known_positions")?;
    let mut last_known_positions = BTreeMap::new();
    let mut prev_pos_key: Option<u64> = None;
    for _ in 0..pos_len {
        let id = r.u64()?;
        let known_pos: [Coord; 3] = r.coord3()?;
        if prev_pos_key.is_some_and(|prev| id <= prev) {
            return Err("last_known_positions keys must be strictly ascending".into());
        }
        prev_pos_key = Some(id);
        last_known_positions.insert(id, known_pos);
    }

    r.finish(DeepWardenState {
        pos,
        health,
        max_health,
        phase,
        warning,
        anger_by_target,
        anger_decay_accum_ticks,
        sonic_cooldown_ticks,
        elapsed_ticks,
        last_known_positions,
    })
}
