//! 凋蚀首领状态的紧凑二进制编解码与校验。
//!
//! 固定使用小端序与 64 位 [`Coord`]；拒绝截断、尾随字节、未知版本与非法健康/阶段不变量。

use crate::boss_beacon_codec::{CodecReader, CodecWriter, TAG_WITHER};
use crate::wither_boss::{WitherBossState, WitherPhase};

/// 将 [`WitherBossState`] 编码为紧凑二进制字节流。
pub fn encode_wither_boss_state(state: &WitherBossState) -> Vec<u8> {
    let mut w = CodecWriter::with_header(TAG_WITHER);
    w.put_coord3(state.pos);
    w.put_u32(state.health);
    w.put_u32(state.max_health);
    match state.phase {
        WitherPhase::SpawningCharge {
            charge_remaining_ticks,
        } => {
            w.put_u8(0);
            w.put_u32(charge_remaining_ticks);
        }
        WitherPhase::Airborne => w.put_u8(1),
        WitherPhase::ArmoredCharge => w.put_u8(2),
        WitherPhase::Defeated => w.put_u8(3),
    }
    w.put_u64(state.elapsed_ticks);
    w.put_u32(state.primary_cooldown_ticks);
    w.put_u32(state.side_cooldown_ticks);
    w.put_u8(state.shot_counter);
    w.put_bool(state.star_core_dropped);
    w.finish()
}

/// 解码并校验 [`WitherBossState`] 字节流。
pub fn decode_wither_boss_state(bytes: &[u8]) -> Result<WitherBossState, String> {
    let mut r = CodecReader::new(bytes, TAG_WITHER)?;
    let pos = r.coord3()?;
    let health = r.u32()?;
    let max_health = r.u32()?;
    let phase = match r.u8()? {
        0 => WitherPhase::SpawningCharge {
            charge_remaining_ticks: r.u32()?,
        },
        1 => WitherPhase::Airborne,
        2 => WitherPhase::ArmoredCharge,
        3 => WitherPhase::Defeated,
        other => return Err(format!("invalid wither phase tag: {other}")),
    };
    let elapsed_ticks = r.u64()?;
    let primary_cooldown_ticks = r.u32()?;
    let side_cooldown_ticks = r.u32()?;
    let shot_counter = r.u8()?;
    let star_core_dropped = r.bool()?;
    if max_health == 0 || health > max_health {
        return Err("invalid wither health bounds".into());
    }
    if matches!(phase, WitherPhase::Defeated) != (health == 0) {
        return Err("wither defeated phase must match zero health".into());
    }
    if matches!(phase, WitherPhase::ArmoredCharge) && health > max_health / 2 {
        return Err("wither armored phase requires health at or below half".into());
    }
    r.finish(WitherBossState {
        pos,
        health,
        max_health,
        phase,
        elapsed_ticks,
        primary_cooldown_ticks,
        side_cooldown_ticks,
        shot_counter,
        star_core_dropped,
    })
}
